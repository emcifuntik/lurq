package dev.lurq.mobiledemo;

import android.os.Bundle;
import androidx.core.view.WindowCompat;
import com.google.androidgamesdk.GameActivity;

/** The window. Everything else is in the library, from its {@code android_main} on. */
public class MainActivity extends GameActivity {
  static {
    System.loadLibrary("mobile_demo");
  }

  @Override
  protected void onCreate(Bundle state) {
    super.onCreate(state);
    // Under the system's bars, as Android 15 and later have it by themselves: before, the system would keep the window
    // out of the bars and the keyboard, and the safe area would count them a second time.
    WindowCompat.setDecorFitsSystemWindows(getWindow(), false);
  }
}
