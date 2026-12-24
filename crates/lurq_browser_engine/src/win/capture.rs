use std::{
  os::windows::io::{FromRawHandle, OwnedHandle},
  sync::{Arc, Condvar, Mutex},
  time::{Duration, Instant},
};

use windows::{
  Foundation::{TimeSpan, TypedEventHandler},
  Graphics::{
    Capture::{Direct3D11CaptureFrame, Direct3D11CaptureFramePool, GraphicsCaptureItem, GraphicsCaptureSession},
    DirectX::{Direct3D11::IDirect3DDevice, DirectXPixelFormat},
    SizeInt32,
  },
  Win32::{
    Foundation::{GENERIC_ALL, HANDLE, HMODULE, LUID},
    Graphics::{
      Direct3D::D3D_DRIVER_TYPE_UNKNOWN,
      Direct3D11::{
        D3D11_BOX, D3D11_CREATE_DEVICE_BGRA_SUPPORT, D3D11_FENCE_FLAG_SHARED, D3D11_SDK_VERSION, D3D11_TEXTURE2D_DESC,
        D3D11CreateDevice, ID3D11Device, ID3D11Device5, ID3D11DeviceContext4, ID3D11Fence, ID3D11Multithread,
        ID3D11Texture2D,
      },
      Dxgi::{
        Common::{DXGI_FORMAT_B8G8R8A8_UNORM, DXGI_SAMPLE_DESC},
        CreateDXGIFactory1, DXGI_SHARED_RESOURCE_READ, IDXGIAdapter, IDXGIDevice, IDXGIFactory4, IDXGIResource1,
      },
    },
    System::WinRT::Direct3D11::{CreateDirect3D11DeviceFromDXGIDevice, IDirect3DDxgiInterfaceAccess},
  },
  core::{Interface, PCWSTR, Result},
};

use crate::{Frame, FrameSink, FrameStats, Textures};

/// One on the screen, one drawn by the card, one ready and one being drawn into.
const BUFFERS: i32 = 4;
const WRITTEN: Duration = Duration::from_millis(50);
/// lurq knows a box's new size only once it has drawn it, a frame after the layout.
const SETTLES: Duration = Duration::from_millis(300);
const LOOK: Duration = Duration::from_millis(2);

/// The page's size in physical pixels, and its scale.
pub(super) type Laid = ((u32, u32), f64);

#[derive(Default)]
struct Told {
  frame: bool,
  look: bool,
  stop: bool,
}

#[derive(Default)]
pub struct Bell {
  told: Mutex<Told>,
  rung: Condvar,
  pub stats: Mutex<FrameStats>,
}

impl Bell {
  fn ring(&self, tell: impl FnOnce(&mut Told)) {
    tell(&mut self.told.lock().unwrap());
    self.rung.notify_one();
  }

  pub fn look(&self) {
    self.ring(|told| told.look = true);
  }

  pub fn stop(&self) {
    self.ring(|told| told.stop = true);
  }
}

struct Card {
  adapter: (u32, i32),
  context: ID3D11DeviceContext4,
  capture: IDirect3DDevice,
  fence: ID3D11Fence,
  told: u64,
  pixel: ID3D11Texture2D,
}

impl Card {
  fn on(adapter: (u32, i32)) -> Result<Self> {
    unsafe {
      let cards: IDXGIFactory4 = CreateDXGIFactory1()?;
      let card: IDXGIAdapter = cards.EnumAdapterByLuid(LUID {
        LowPart: adapter.0,
        HighPart: adapter.1,
      })?;
      let (mut device, mut context) = (None, None);
      D3D11CreateDevice(
        &card,
        D3D_DRIVER_TYPE_UNKNOWN,
        HMODULE::default(),
        D3D11_CREATE_DEVICE_BGRA_SUPPORT,
        None,
        D3D11_SDK_VERSION,
        Some(&mut device),
        None,
        Some(&mut context),
      )?;
      let device: ID3D11Device = device.ok_or_else(windows::core::Error::empty)?;
      let context = context.ok_or_else(windows::core::Error::empty)?;
      let _ = context.cast::<ID3D11Multithread>()?.SetMultithreadProtected(true);
      let capture = CreateDirect3D11DeviceFromDXGIDevice(&device.cast::<IDXGIDevice>()?)?.cast()?;
      let mut fence: Option<ID3D11Fence> = None;
      device
        .cast::<ID3D11Device5>()?
        .CreateFence(0, D3D11_FENCE_FLAG_SHARED, &mut fence)?;
      let one = D3D11_TEXTURE2D_DESC {
        Width: 1,
        Height: 1,
        MipLevels: 1,
        ArraySize: 1,
        Format: DXGI_FORMAT_B8G8R8A8_UNORM,
        SampleDesc: DXGI_SAMPLE_DESC { Count: 1, Quality: 0 },
        ..Default::default()
      };
      let mut pixel = None;
      device.CreateTexture2D(&one, None, Some(&mut pixel))?;
      Ok(Self {
        adapter,
        context: context.cast()?,
        capture,
        fence: fence.ok_or_else(windows::core::Error::empty)?,
        told: 0,
        pixel: pixel.ok_or_else(windows::core::Error::empty)?,
      })
    }
  }

  /// The value the fence reaches once `frame` is written.
  fn written(&mut self, frame: &ID3D11Texture2D) -> Result<u64> {
    self.told += 1;
    let part = D3D11_BOX {
      left: 0,
      top: 0,
      front: 0,
      right: 1,
      bottom: 1,
      back: 1,
    };
    // The card reads a pixel of the frame, so that the fence waits for what the compositor still draws into it.
    unsafe {
      self
        .context
        .CopySubresourceRegion(&self.pixel, 0, 0, 0, 0, frame, 0, Some(&part));
      self.context.Signal(&self.fence, self.told)?;
      self.context.Flush();
    }
    Ok(self.told)
  }

  fn wait(&self, value: u64) {
    let from = Instant::now();
    while unsafe { self.fence.GetCompletedValue() } < value && from.elapsed() < WRITTEN {
      std::thread::sleep(Duration::from_micros(100));
    }
  }
}

/// The compositor draws into the frame's texture again once this is dropped.
pub struct Lease(Direct3D11CaptureFrame);

impl Drop for Lease {
  fn drop(&mut self) {
    let _ = self.0.Close();
  }
}

struct Pool {
  pool: Direct3D11CaptureFramePool,
  session: GraphicsCaptureSession,
  size: (u32, u32),
  known: Vec<ID3D11Texture2D>,
}

impl Pool {
  fn start(
    card: &Card,
    item: &GraphicsCaptureItem,
    size: (u32, u32),
    bell: &Arc<Bell>,
    interval: Duration,
  ) -> Result<Self> {
    let pool = Direct3D11CaptureFramePool::CreateFreeThreaded(&card.capture, FORMAT, BUFFERS, sized(size))?;
    let told = Arc::clone(bell);
    pool.FrameArrived(&TypedEventHandler::new(move |_, _| {
      told.ring(|told| told.frame = true);
      Ok(())
    }))?;
    let session = pool.CreateCaptureSession(item)?;
    let _ = session.SetIsCursorCaptureEnabled(false);
    let _ = session.SetIsBorderRequired(false);
    // Fails before Windows 11 24H2.
    let _ = session.SetMinUpdateInterval(TimeSpan {
      Duration: (interval.as_nanos() / 100) as i64,
    });
    session.StartCapture()?;
    Ok(Self {
      pool,
      session,
      size,
      known: Vec::new(),
    })
  }

  fn resize(&mut self, card: &Card, size: (u32, u32)) -> Result<()> {
    self.pool.Recreate(&card.capture, FORMAT, BUFFERS, sized(size))?;
    self.known.clear();
    self.size = size;
    Ok(())
  }

  fn newest(&self, captured: &mut u64) -> Option<Lease> {
    let mut newest = None;
    while let Ok(frame) = self.pool.TryGetNextFrame() {
      *captured += 1;
      newest = Some(Lease(frame));
    }
    newest
  }

  /// `None` for a frame still of the size before.
  fn frame(&mut self, card: &mut Card, lease: Lease) -> Result<Option<Frame>> {
    if lease.0.ContentSize()? != sized(self.size) {
      return Ok(None);
    }
    let source: ID3D11Texture2D = unsafe {
      lease
        .0
        .Surface()?
        .cast::<IDirect3DDxgiInterfaceAccess>()?
        .GetInterface()?
    };
    let ready = card.written(&source)?;
    let known = self.known.iter().position(|known| *known == source);
    let texture = known.unwrap_or(self.known.len());
    let mut textures = None;
    if known.is_none() {
      self.known.push(source);
      textures = Some(self.share(card)?);
      // New textures have no frame before this one to show meanwhile.
      card.wait(ready);
    }
    Ok(Some(Frame {
      size: self.size,
      textures,
      texture,
      ready,
      lease,
    }))
  }

  fn share(&self, card: &Card) -> Result<Textures> {
    // SAFETY: each handle was just made, and nothing else closes it.
    let owned = |handle: HANDLE| unsafe { OwnedHandle::from_raw_handle(handle.0) };
    let textures = self
      .known
      .iter()
      .map(|texture| {
        unsafe {
          texture
            .cast::<IDXGIResource1>()?
            .CreateSharedHandle(None, DXGI_SHARED_RESOURCE_READ.0, PCWSTR::null())
        }
        .map(owned)
      })
      .collect::<Result<_>>()?;
    let fence = owned(unsafe { card.fence.CreateSharedHandle(None, GENERIC_ALL.0, PCWSTR::null())? });
    Ok(Textures { textures, fence })
  }
}

impl Drop for Pool {
  fn drop(&mut self) {
    let _ = self.session.Close();
    let _ = self.pool.Close();
  }
}

const FORMAT: DirectXPixelFormat = DirectXPixelFormat::B8G8R8A8UIntNormalized;

fn sized((width, height): (u32, u32)) -> SizeInt32 {
  SizeInt32 {
    Width: width as i32,
    Height: height as i32,
  }
}

pub fn run(
  item: GraphicsCaptureItem,
  sink: Arc<dyn FrameSink>,
  bell: Arc<Bell>,
  interval: Duration,
  seen: impl Fn(Option<Laid>) + Send,
) {
  let mut card: Option<Card> = None;
  let mut pool: Option<Pool> = None;
  let mut laid: Option<Laid> = None;
  let mut looked = Instant::now();
  let (mut captured, mut shown) = (0, 0);
  loop {
    let (stop, look) = {
      let mut told = bell.told.lock().unwrap();
      // No event tells of a new size or a card.
      let awaits = (laid.is_some() && pool.is_none()) || looked.elapsed() < SETTLES;
      while !(told.frame || told.look || told.stop) {
        if awaits {
          told = bell.rung.wait_timeout(told, LOOK).unwrap().0;
          break;
        }
        told = bell.rung.wait(told).unwrap();
      }
      let now = std::mem::take(&mut *told);
      (now.stop, now.look)
    };
    if stop {
      return;
    }
    if look {
      looked = Instant::now();
    }
    let Some(size) = sink.size() else {
      // Taken from one window to another it is in none for a moment.
      if laid.is_some() && looked.elapsed() >= SETTLES {
        (laid, pool) = (None, None);
        seen(None);
      }
      continue;
    };
    let wanted = (size, sink.scale());
    if laid != Some(wanted) {
      laid = Some(wanted);
      looked = Instant::now();
      seen(laid);
    }
    let Some(adapter) = sink.adapter() else { continue };
    if card.as_ref().is_none_or(|card| card.adapter != adapter) {
      pool = None;
      card = Card::on(adapter).ok();
    }
    let Some(card) = card.as_mut() else {
      std::thread::sleep(Duration::from_millis(100));
      continue;
    };
    match &mut pool {
      Some(pool) if pool.size != size => drop(pool.resize(card, size)),
      Some(_) => {}
      None => pool = Pool::start(card, &item, size, &bell, interval).ok(),
    }
    let Some(pool) = pool.as_mut() else { continue };
    if let Some(lease) = pool.newest(&mut captured)
      && let Ok(Some(frame)) = pool.frame(card, lease)
    {
      sink.show(frame);
      shown += 1;
    }
    *bell.stats.lock().unwrap() = FrameStats { captured, shown };
  }
}
