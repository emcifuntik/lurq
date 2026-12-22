//! The design system's components, and what a theme styles them with.
//!
//! A component here is built like any other in lurq, by a builder that goes
//! where an element goes: `Button::new("Save").variant(ButtonVariant::Primary)`.
//! What it looks like is the theme's to say, in three layers:
//!
//! - **Tokens**: the palette and the scales of `lurq::app::theme`.
//! - **Recipes** ([`Recipe`]): for each component, the style of each of its parts ([`PartStyle`]) in each case: always,
//!   for a variant, for a size, in a state. The design's recipes are the default; a theme lays rules over one, replaces
//!   one whole, or starts with none ([`ThemeDefinition::bare`](crate::app::theme::ThemeDefinition::bare)).
//! - **Renderers**: what builds a component's nodes from its recipe. A theme may give a component, or one part of it,
//!   another.
//!
//! A component being built takes the theme of the component being rendered
//! around it ([`current_theme`]), so it needs no context passed to it, and
//! what renders it renders again when the theme changes.

mod accordion;
mod action_bar;
mod action_sheet;
mod ai_label;
mod alert;
mod angle_slider;
mod audio_player;
mod audio_queue;
mod avatar;
mod back_to_top;
mod badge;
mod banner;
#[cfg(feature = "canvas")]
mod bar_chart;
mod bar_list;
mod blockquote;
mod breadcrumb;
pub(crate) mod bulleted_list;
mod button;
mod button_group;
mod calendar;
mod callout;
mod card;
mod carousel;
mod cascader;
#[cfg(feature = "canvas")]
mod chart;
mod checkbox;
mod chip;
mod choice_card;
mod code_block;
mod code_tokens;
mod collapsible;
mod color_field;
mod color_picker;
mod color_swatch;
mod column_view;
mod combobox;
mod command_bar;
mod command_palette;
mod context_menu;
mod data_grid;
mod data_list;
mod date_field;
mod date_picker;
mod date_range_picker;
mod dialog;
mod dock_layout;
mod document_tabs;
mod drawer;
mod drop_zone;
pub(crate) mod edit_menu;
mod editable;
mod empty_state;
pub(crate) mod engine_look;
mod event_calendar;
mod expandable_tile;
mod fab;
mod fading_text;
mod field;
mod fieldset;
mod file_upload;
mod find_bar;
mod floating_panel;
mod gallery;
#[cfg(feature = "canvas")]
mod gauge;
#[cfg(feature = "canvas")]
mod heatmap;
mod highlight;
mod hover_card;
mod icon;
pub mod icons;
mod info_label;
mod input;
mod input_group;
mod input_otp;
pub(crate) mod instances;
mod kbd;
mod lightbox;
#[cfg(feature = "canvas")]
mod line_chart;
mod link;
mod link_preview;
#[cfg(feature = "markdown")]
mod link_trigger;
mod list_item;
mod listbox;
mod media_captions;
mod media_events;
mod media_speed_menu;
mod media_time;
mod media_volume;
mod mentions;
mod menu;
mod menubar;
mod message_box;
mod meter;
mod month_picker;
mod multi_select;
mod navbar;
mod navigation_menu;
mod node_edits;
mod notification;
mod notification_center;
mod number_input;
mod opening_rows;
mod outcome;
mod pagination;
mod part_ids;
mod part_style;
mod password_input;
mod path_field;
mod persona;
mod picture;
#[cfg(feature = "canvas")]
mod pie_chart;
mod play_button;
mod popconfirm;
mod popover;
mod progress;
mod progress_dialog;
mod property_grid;
mod qr_code;
#[cfg(feature = "canvas")]
mod radar_chart;
mod radio;
mod rating;
mod recipe;
mod reveal;
#[cfg(feature = "markdown")]
pub(crate) mod rich_text_editor;
#[cfg(feature = "canvas")]
mod scatter_chart;
mod scroll_area;
mod search_field;
mod seek_bar;
mod segmented;
mod select;
mod select_trigger;
mod selection;
mod selection_marquee;
mod separator;
mod settings_card;
pub(crate) mod shared;
mod sheet;
mod shortcut_recorder;
mod sidebar;
#[cfg(feature = "canvas")]
mod signature_pad;
mod skeleton;
mod slide;
mod slider;
mod sortable_list;
#[cfg(feature = "canvas")]
mod sparkline;
mod spinner;
mod splitter;
mod stat_card;
mod status_bar;
mod status_label;
mod steps;
mod swatch_picker;
mod switch;
mod table;
mod table_of_contents;
mod tabs;
mod tag;
mod teaching_tip;
mod text_box;
mod textarea;
pub(crate) mod theme;
mod time_field;
mod time_picker;
mod timeline;
pub(crate) mod tip;
mod toast;
mod toggle;
mod toggle_group;
mod toggletip;
mod token_input;
mod token_list;
mod toolbar;
mod tooltip;
mod transfer;
mod tray_popover;
mod tree_select;
mod tree_view;
mod video_player;
mod watermark;
mod waveform;
mod window_chrome;
mod window_tabs;
mod year_picker;

pub use accordion::{Accordion, AccordionItem, AccordionPart, AccordionRenderer, AccordionState, AccordionView};
pub use action_bar::{
  ActionBar, ActionBarAction, ActionBarPart, ActionBarRenderer, ActionBarSide, ActionBarState, ActionBarView,
};
pub use action_sheet::{ActionSheet, ActionSheetPart, ActionSheetRenderer, ActionSheetState, ActionSheetView};
pub use ai_label::{AiLabel, AiLabelPart, AiLabelRenderer, AiLabelSize, AiLabelState, AiLabelView};
pub use alert::{Alert, AlertPart, AlertRenderer, AlertState, AlertVariant, AlertView};
pub use angle_slider::{
  AngleSlider, AngleSliderPart, AngleSliderRenderer, AngleSliderState, AngleSliderView, AngleText,
};
pub use audio_player::{
  AUDIO_MINI_NARROW, AUDIO_MINI_TIME_FROM, AUDIO_MINI_VOLUME_FROM, AudioControls, AudioPlayer, AudioPlayerPart,
  AudioPlayerRenderer, AudioPlayerState, AudioPlayerVariant, AudioPlayerView, AudioRepeat, VOICE_RATES,
  audio_rate_text,
};
pub use audio_queue::{
  AudioQueue, AudioQueueItem, AudioQueuePart, AudioQueueRenderer, AudioQueueState, AudioQueueView,
};
pub use avatar::{
  Avatar, AvatarGroup, AvatarGroupPart, AvatarGroupRenderer, AvatarGroupSize, AvatarGroupView, AvatarPart,
  AvatarPresence, AvatarRenderer, AvatarShape, AvatarSize, AvatarState, AvatarView, Presence,
};
pub use back_to_top::{
  BACK_TO_TOP_THRESHOLD, BackToTop, BackToTopPart, BackToTopRenderer, BackToTopState, BackToTopView,
};
pub use badge::{Badge, BadgePart, BadgeRenderer, BadgeShape, BadgeSize, BadgeState, BadgeVariant, BadgeView};
pub use banner::{Banner, BannerPart, BannerRenderer, BannerState, BannerView};
#[cfg(feature = "canvas")]
pub use bar_chart::{BarChart, BarChartPart, BarChartState};
pub use bar_list::{BarList, BarListItem, BarListPart, BarListRenderer, BarListRow, BarListState, BarListView};
pub use blockquote::{Blockquote, BlockquotePart, BlockquoteRenderer, BlockquoteState, BlockquoteView};
pub use breadcrumb::{
  Breadcrumb, BreadcrumbPart, BreadcrumbPartRenderer, BreadcrumbRenderer, BreadcrumbSeparator, BreadcrumbState,
  BreadcrumbStep, BreadcrumbVariant, BreadcrumbView,
};
pub use bulleted_list::{
  BulletedList, BulletedListItem, BulletedListMarker, BulletedListPart, BulletedListRenderer, BulletedListState,
  BulletedListView,
};
pub use button::{
  Button, ButtonPart, ButtonPartRenderer, ButtonRenderer, ButtonShape, ButtonSize, ButtonState, ButtonVariant,
  ButtonView,
};
pub use button_group::{
  ButtonGroup, ButtonGroupPart, ButtonGroupRenderer, ButtonGroupSize, ButtonGroupState, ButtonGroupVariant,
};
pub use calendar::{
  Calendar, CalendarChoice, CalendarHeading, CalendarKeys, CalendarPart, CalendarRenderer, CalendarState, CalendarView,
  DateMemory,
};
pub use callout::{Callout, CalloutPart, CalloutRenderer, CalloutState, CalloutView};
pub use card::{Card, CardPart, CardRenderer, CardSize, CardState, CardVariant, CardView};
pub use carousel::{Carousel, CarouselPart, CarouselRenderer, CarouselState, CarouselView};
pub use cascader::{Cascader, CascaderPart, CascaderRenderer, CascaderSize, CascaderState, CascaderView};
#[cfg(feature = "canvas")]
pub use chart::ChartLabel;
#[cfg(feature = "canvas")]
pub use chart::{
  BandScale, BarEnd, ChartArea, ChartAxis, ChartFrame, ChartLegend, ChartLegendItem, ChartLegendPart,
  ChartLegendRenderer, ChartLegendShape, ChartLegendState, ChartLegendView, ChartLook, ChartMotion, ChartPart,
  ChartPlot, ChartPoint, ChartProps, ChartRenderer, ChartSeries, ChartSize, ChartState, ChartTick, ChartTip,
  ChartTooltip, ChartTooltipPart, ChartTooltipRenderer, ChartTooltipRow, ChartTooltipView, ChartView, LinearScale,
  TipPlace, chart_motion, chart_recipe, default_value_text, nearest, nearest_sorted, series_color, snap as chart_snap,
  step as chart_step,
};
pub use checkbox::{
  Checkbox, CheckboxGroup, CheckboxGroupPart, CheckboxGroupRenderer, CheckboxGroupState, CheckboxGroupView,
  CheckboxPart, CheckboxRenderer, CheckboxState, CheckboxView,
};
pub use chip::{
  Chip, ChipGroup, ChipGroupPart, ChipGroupRenderer, ChipGroupState, ChipPart, ChipRenderer, ChipState, ChipView,
};
pub use choice_card::{
  CheckboxCard, CheckboxCardGroup, ChoiceCardGroupPart, ChoiceCardGroupRenderer, ChoiceCardGroupState,
  ChoiceCardGroupView, ChoiceCardKind, ChoiceCardPart, ChoiceCardRenderer, ChoiceCardState, ChoiceCardView, RadioCard,
  RadioCardGroup,
};
pub use code_block::{
  CODE_BLOCK_COPIED_FOR, CODE_BLOCK_ROW_HEIGHT, CODE_BLOCK_WINDOWED_LINES, CodeBlock, CodeBlockFoldIcon, CodeBlockMeta,
  CodeBlockPart, CodeBlockRenderer, CodeBlockState, CodeBlockView,
};
pub use collapsible::{Collapsible, CollapsiblePart, CollapsibleRenderer, CollapsibleState, CollapsibleView};
pub use color_field::{
  ColorField, ColorFieldPart, ColorFieldRenderer, ColorFieldSize, ColorFieldState, ColorFieldView, FieldColor,
};
pub use color_picker::{
  ColorFormat, ColorPicker, ColorPickerPart, ColorPickerRenderer, ColorPickerState, ColorPickerView,
};
pub use color_swatch::{
  ColorSwatch, ColorSwatchPart, ColorSwatchRenderer, ColorSwatchShape, ColorSwatchSize, ColorSwatchState,
  ColorSwatchView,
};
pub use column_view::{
  ColumnView, ColumnViewColumn, ColumnViewItem, ColumnViewPart, ColumnViewRenderer, ColumnViewState, ColumnViewView,
};
pub use combobox::{Combobox, ComboboxPart, ComboboxRenderer, ComboboxSize, ComboboxState, ComboboxView};
pub use command_bar::{
  CommandBar, CommandBarCommand, CommandBarCommandPart, CommandBarCommandRenderer, CommandBarCommandState,
  CommandBarCommandView, CommandBarPart, CommandBarRenderer, CommandBarState, CommandBarTab, CommandBarView,
};
pub use command_palette::{
  CommandFilter, CommandItem, CommandPalette, CommandPalettePart, CommandPaletteRenderer, CommandPaletteState,
  CommandPaletteView, matches_every_word,
};
pub use context_menu::{ContextMenu, ContextMenuPart, ContextMenuRenderer, ContextMenuState, ContextMenuView};
pub use data_grid::DataGrid;
pub use data_list::{
  DataList, DataListItem, DataListOrientation, DataListPart, DataListRenderer, DataListState, DataListView,
};
pub use date_field::{
  DateField, DateFieldPart, DateFieldRenderer, DateFieldSize, DateFieldState, DateFieldView, FieldValue,
  SegmentFieldView, SegmentShown,
};
pub use date_picker::{
  DatePicker, DatePickerPart, DatePickerRenderer, DatePickerSize, DatePickerState, DatePickerView, Picked,
  PickerRenderer, PickerView,
};
pub use date_range_picker::{DateRangePicker, DateRangePickerRenderer, DateRangePickerView};
pub use dialog::{Dialog, DialogFocus, DialogPart, DialogRenderer, DialogSize, DialogState, DialogView};
pub use dock_layout::{
  DockCloseEvent, DockDocuments, DockFloat, DockGroup, DockHidden, DockLayout, DockLayoutPart, DockLayoutRenderer,
  DockLayoutState, DockLayoutView, DockNode, DockPanel, DockPlace, DockSide, DockSplit, DockState, DockStateParseError,
};
pub use document_tabs::{
  DocumentTab, DocumentTabEntry, DocumentTabs, DocumentTabsPart, DocumentTabsRenderer, DocumentTabsState,
  DocumentTabsView,
};
pub use drawer::{Drawer, DrawerPart, DrawerRenderer, DrawerState, DrawerView};
pub use drop_zone::{
  DropZone, DropZonePart, DropZoneRenderer, DropZoneState, DropZoneView, RejectReason, RejectedFile,
};
pub use editable::{Editable, EditablePart, EditableRenderer, EditableState, EditableView};
pub use empty_state::{
  EmptyState, EmptyStatePart, EmptyStateRenderer, EmptyStateSize, EmptyStateState, EmptyStateView,
};
pub use event_calendar::{
  CalendarEvent, CalendarEventVariant, EventCalendar, EventCalendarForm, EventCalendarPart, EventCalendarPeriod,
  EventCalendarRenderer, EventCalendarState, EventCalendarView, ShownEvent,
};
pub use expandable_tile::{
  ExpandableTile, ExpandableTilePart, ExpandableTileRenderer, ExpandableTileState, ExpandableTileView,
};
pub use fab::{Fab, FabPart, FabRenderer, FabState};
pub use fading_text::{FadingText, FadingTextPart, FadingTextRenderer, FadingTextView};
pub use field::{Field, FieldControl, FieldPart, FieldRenderer, FieldState, FieldView, InField};
pub use fieldset::{
  ErrorSummary, ErrorSummaryPart, ErrorSummaryRenderer, ErrorSummaryState, ErrorSummaryView, FieldError, Fieldset,
  FieldsetPart, FieldsetRenderer, FieldsetState, FieldsetVariant, FieldsetView,
};
pub use file_upload::{
  FileUpload, FileUploadPart, FileUploadRenderer, FileUploadState, FileUploadView, UploadFile, UploadState,
};
pub use find_bar::{FindBar, FindBarPart, FindBarRenderer, FindBarState, FindBarView};
pub use floating_panel::{
  FloatingPanel, FloatingPanelPart, FloatingPanelRenderer, FloatingPanelState, FloatingPanelView, FloatingPanels,
  PanelHeader, PanelHeaderPart, PanelHeaderRenderer, PanelHeaderState, PanelHeaderView, PanelPosition, PanelSize,
};
pub use gallery::{
  GALLERY_LEAST_PICTURE, Gallery, GalleryKey, GalleryPart, GalleryRenderer, GalleryState, GalleryView,
};
#[cfg(feature = "canvas")]
pub use gauge::{Gauge, GaugePart, GaugeRenderer, GaugeView};
#[cfg(feature = "canvas")]
pub use heatmap::{Heatmap, HeatmapPart};
#[cfg(feature = "markdown")]
pub(crate) use highlight::fill_of;
pub use highlight::{FindError, FindOptions, Highlight, HighlightPart, HighlightRenderer, HighlightView, find_matches};
pub use hover_card::{HoverCard, HoverCardPart, HoverCardRenderer, HoverCardState, HoverCardView};
pub use icon::{Icon, SPIN, SPIN_PERIOD, SpinMotion};
pub use info_label::{InfoLabel, InfoLabelPart, InfoLabelRenderer, InfoLabelState, InfoLabelView};
pub use input::{Input, InputPart, InputRenderer, InputSize, InputState, InputView};
pub use input_group::{
  InputAddon, InputGroup, InputGroupPart, InputGroupRenderer, InputGroupSize, InputGroupState, InputGroupView,
};
pub(crate) use input_otp::keyframes as input_otp_keyframes;
pub use input_otp::{
  INPUT_OTP_CARET_BLINK, INPUT_OTP_CARET_PERIOD, InputOtp, InputOtpKind, InputOtpPart, InputOtpRenderer, InputOtpSize,
  InputOtpState, InputOtpView,
};
pub use kbd::{
  InlineCode, InlineCodePart, InlineCodeRenderer, InlineCodeView, Kbd, KbdKey, KbdPart, KbdRenderer, KbdSize, KbdState,
  KbdVariant, KbdView, KeyPlatform,
};
pub use lightbox::{Lightbox, LightboxPart, LightboxRenderer, LightboxState, LightboxVariant, LightboxView};
#[cfg(feature = "canvas")]
pub use line_chart::{AreaChart, LineChart, LineChartPart, LineChartState, LineCurve, line_values_looked_at};
pub use link::{Link, LinkPart, LinkRenderer, LinkState, LinkView};
pub use link_preview::{
  LINK_PREVIEW_PICTURE_RATIO, LinkImage, LinkPreview, LinkPreviewPart, LinkPreviewRenderer, LinkPreviewState,
  LinkPreviewVariant, LinkPreviewView,
};
#[cfg(feature = "markdown")]
pub use link_trigger::{LINK_OFFERS_LIMIT, LinkOffer, LinkSource, LinkTrigger};
pub use list_item::{
  LeadingAlign, List, ListItem, ListItemPart, ListItemRenderer, ListItemState, ListItemView, ListPart, ListRenderer,
  ListState, ListView,
};
pub use listbox::{Listbox, ListboxOption, ListboxPart, ListboxRenderer, ListboxState, ListboxView};
pub use media_captions::{MediaCaptions, MediaCue};
pub use media_speed_menu::{
  MediaSpeedMenu, MediaSpeedMenuPart, MediaSpeedMenuRenderer, MediaSpeedMenuState, MediaSpeedMenuView,
};
pub use media_time::{
  MEDIA_RATES, MediaTime, MediaTimePart, MediaTimeRenderer, MediaTimeSize, MediaTimeState, MediaTimeView,
  media_rate_text, media_time_text,
};
pub use media_volume::{
  MediaVolume, MediaVolumePart, MediaVolumeRenderer, MediaVolumeSize, MediaVolumeState, MediaVolumeView,
};
pub use mentions::{
  MENTIONS_LIMIT, Mention, MentionSource, Mentions, MentionsController, MentionsPart, MentionsRenderer, MentionsSize,
  MentionsState, MentionsView,
};
pub use menu::{
  Menu, MenuEntry, MenuItem, MenuItemPart, MenuItemRenderer, MenuItemState, MenuItemView, MenuKeys, MenuPart,
  MenuRenderer, MenuState, MenuView, SubmenuOpen,
};
pub use menubar::{Menubar, MenubarMenu, MenubarPart, MenubarRenderer, MenubarState, MenubarView};
pub use message_box::{
  MessageBox, MessageBoxAnswer, MessageBoxPart, MessageBoxRenderer, MessageBoxRole, MessageBoxState, MessageBoxVariant,
  MessageBoxView,
};
pub use meter::{Meter, MeterPart, MeterRenderer, MeterSegment, MeterState, MeterVariant, MeterView};
pub use month_picker::{
  CellShown, MonthPicker, MonthPickerPart, MonthPickerRenderer, MonthPickerState, MonthPickerView, PeriodsView,
};
pub use multi_select::{
  MultiSelect, MultiSelectPart, MultiSelectRenderer, MultiSelectSize, MultiSelectState, MultiSelectView,
};
pub use navbar::{Navbar, NavbarBrand, NavbarPart, NavbarRenderer, NavbarState, NavbarView};
pub use navigation_menu::{
  NavItem, NavLink, NavPanel, NavigationMenu, NavigationMenuPart, NavigationMenuRenderer, NavigationMenuState,
  NavigationMenuVariant, NavigationMenuView,
};
pub use notification::{
  Notification, NotificationPart, NotificationRenderer, NotificationState, NotificationVariant, NotificationView,
};
pub use notification_center::{
  NotificationCenter, NotificationCenterPart, NotificationCenterRenderer, NotificationCenterState,
  NotificationCenterView,
};
pub use number_input::{
  NumberFormat, NumberInput, NumberInputLayout, NumberInputPart, NumberInputRenderer, NumberInputSize,
  NumberInputState, NumberInputView,
};
pub use outcome::{Outcome, OutcomePart, OutcomeRenderer, OutcomeState, OutcomeVariant, OutcomeView};
pub use pagination::{PageItem, Pagination, PaginationPart, PaginationRenderer, PaginationState, PaginationView};
pub use part_style::{
  FontFamily, Length, Opacity, PartAnimation, PartStyle, PartTransition, TextPatch, TransitionDuration,
  TransitionEasing,
};
pub use password_input::{
  PasswordInput, PasswordInputPart, PasswordInputRenderer, PasswordInputSize, PasswordInputState, PasswordInputView,
  PasswordStrength,
};
pub use path_field::{
  PathField, PathFieldPart, PathFieldRenderer, PathFieldSize, PathFieldState, PathFieldView, PathKind,
};
pub use persona::{Persona, PersonaPart, PersonaRenderer, PersonaSize, PersonaState, PersonaView};
pub use picture::{
  PICTURE_LARGE_FROM, PICTURE_SMALL_UP_TO, PICTURE_SMALLEST_UP_TO, Picture, PictureBar, PictureFit, PictureForm,
  PictureLoad, PicturePart, PicturePlaceholder, PictureRenderer, PictureShape, PictureSize, PictureSmall, PictureState,
  PictureVariant, PictureView,
};
#[cfg(feature = "canvas")]
pub use pie_chart::{PieChart, PieChartPart, PieChartState, PieLegendValue, ShareTextFn, default_share_text};
pub use play_button::{
  PlayButton, PlayButtonPart, PlayButtonRenderer, PlayButtonSize, PlayButtonState, PlayButtonVariant, PlayButtonView,
};
pub use popconfirm::{Popconfirm, PopconfirmPart, PopconfirmRenderer, PopconfirmState, PopconfirmView};
pub use popover::{Popover, PopoverPart, PopoverRenderer, PopoverView};
pub(crate) use progress::keyframes as progress_keyframes;
pub use progress::{
  PROGRESS_LEAD, PROGRESS_PERIOD, PROGRESS_SEGMENT, Progress, ProgressFormat, ProgressPart, ProgressRenderer,
  ProgressSize, ProgressState, ProgressVariant, ProgressView, RingProgress, RingProgressPart, RingProgressRenderer,
  RingProgressView,
};
pub use progress_dialog::{
  ProgressDialog, ProgressDialogPart, ProgressDialogRenderer, ProgressDialogState, ProgressDialogView,
};
pub use property_grid::{
  CategoryView, EditorContext, PROPERTY_NAME_WIDTH, Property, PropertyCategory, PropertyGrid, PropertyGridPart,
  PropertyGridRenderer, PropertyGridState, PropertyGridView, PropertyRow, PropertyView,
};
pub use qr_code::{QrCode, QrCodePart, QrCodeRenderer, QrCodeState, QrCodeView, QrLevel, QrMatrix, QrRect};
#[cfg(feature = "canvas")]
pub use radar_chart::{RadarChart, RadarChartPart};
pub use radio::{
  Radio, RadioGroup, RadioGroupPart, RadioGroupRenderer, RadioGroupState, RadioGroupView, RadioPart, RadioRenderer,
  RadioSelection, RadioState, RadioView,
};
pub use rating::{
  Rating, RatingPart, RatingPrecision, RatingRenderer, RatingSize, RatingState, RatingValue, RatingValueText,
  RatingView,
};
pub use recipe::{
  Case, Interaction, Name, PartStyles, ROW_STEPS, Recipe, ResolvedPart, ResolvedRecipe, Rule, Selector,
};
pub use reveal::{Reveal, RevealPart, RevealRenderer, RevealState, RevealView};
#[cfg(feature = "markdown")]
pub use rich_text_editor::{
  RICH_TEXT_MAX_ROWS, RICH_TEXT_MIN_ROWS, RichTextController, RichTextEditor, RichTextEditorPart,
  RichTextEditorRenderer, RichTextEditorState, RichTextEditorView, RichTextFormat, RichTextTool,
};
#[cfg(feature = "canvas")]
pub use scatter_chart::{ScatterChart, ScatterChartPart, ScatterChartState};
pub use scroll_area::{
  ScrollArea, ScrollAreaOrientation, ScrollAreaPart, ScrollAreaRenderer, ScrollAreaScrollbars, ScrollAreaState,
  ScrollAreaView,
};
pub use search_field::{
  SearchField, SearchFieldPart, SearchFieldRenderer, SearchFieldSize, SearchFieldState, SearchFieldView,
};
pub use seek_bar::{SeekBar, SeekBarPart, SeekBarRenderer, SeekBarSize, SeekBarState, SeekBarView, SeekPreview};
pub use segmented::{
  SegmentedControl, SegmentedControlPart, SegmentedControlRenderer, SegmentedControlSize, SegmentedControlState,
};
pub use select::{AnySelect, Select, SelectPart, SelectRenderer, SelectSize, SelectState, SelectView};
pub use selection_marquee::{
  Marquee, MarqueeMode, SelectionMarquee, SelectionMarqueePart, SelectionMarqueeRenderer, SelectionMarqueeState,
  SelectionMarqueeView,
};
pub use separator::{Separator, SeparatorOrientation, SeparatorPart, SeparatorRenderer, SeparatorState, SeparatorView};
pub use settings_card::{SettingsCard, SettingsCardPart, SettingsCardRenderer, SettingsCardState, SettingsCardView};
pub use shared::{Choice, FADE_IN, FADE_OUT, IconChoice, Orientation};
pub(crate) use sheet::keyframes as sheet_keyframes;
pub use sheet::{
  SHEET_IN_FROM_BOTTOM, SHEET_IN_FROM_END, SHEET_IN_FROM_START, SHEET_IN_FROM_TOP, SHEET_OUT_TO_BOTTOM,
  SHEET_OUT_TO_END, SHEET_OUT_TO_START, SHEET_OUT_TO_TOP, Sheet, SheetPart, SheetRenderer, SheetSide, SheetSize,
  SheetState, SheetView,
};
pub use shortcut_recorder::{
  ShortcutCheck, ShortcutRecorder, ShortcutRecorderPart, ShortcutRecorderRenderer, ShortcutRecorderSize,
  ShortcutRecorderState, ShortcutRecorderView, ShortcutValue,
};
pub use sidebar::{
  Sidebar, SidebarGroup, SidebarHeading, SidebarHeadingVariant, SidebarItem, SidebarPart, SidebarRenderer,
  SidebarState, SidebarTrigger, SidebarView,
};
#[cfg(feature = "canvas")]
pub use signature_pad::{
  Signature, SignaturePad, SignaturePadPart, SignaturePadRenderer, SignaturePadState, SignaturePadView, SignaturePoint,
  SignatureStroke,
};
pub(crate) use skeleton::keyframes as skeleton_keyframes;
pub use skeleton::{
  SKELETON_PULSE, SKELETON_PULSE_PERIOD, SKELETON_SHIMMER, SKELETON_SHIMMER_PERIOD, Skeleton, SkeletonAnimation,
  SkeletonMotion, SkeletonPart, SkeletonRenderer, SkeletonShape, SkeletonView,
};
pub use slider::{
  RangeSlider, Slider, SliderNumber, SliderOrientation, SliderPart, SliderRenderer, SliderState, SliderView,
};
pub use sortable_list::{
  SORTABLE_LIST_TILT, SortableItem, SortableList, SortableListPart, SortableListRenderer, SortableListState,
  SortableListView, SortableRow, move_rows,
};
#[cfg(feature = "canvas")]
pub use sparkline::{Sparkline, SparklinePart, SparklineRenderer, SparklineView};
pub(crate) use spinner::keyframes as spinner_keyframes;
pub use spinner::{
  LoadingOverlay, LoadingOverlayPart, LoadingOverlayRenderer, LoadingOverlayState, LoadingOverlayView, PageLoader,
  PageLoaderPart, PageLoaderRenderer, PageLoaderState, PageLoaderView, SPINNER_BARS, SPINNER_BARS_PERIOD, SPINNER_DOTS,
  SPINNER_DOTS_PERIOD, Spinner, SpinnerKind, SpinnerPart, SpinnerRenderer, SpinnerSize, SpinnerState, SpinnerVariant,
  SpinnerView,
};
pub use splitter::{
  Splitter, SplitterOrientation, SplitterPane, SplitterPart, SplitterRenderer, SplitterState, SplitterView,
};
pub use stat_card::{
  StatCard, StatCardPart, StatCardRenderer, StatCardSize, StatCardState, StatCardVariant, StatCardView,
};
pub use status_bar::{
  StatusBar, StatusBarPart, StatusBarRenderer, StatusBarState, StatusBarVariant, StatusBarView, StatusEntry,
  StatusItem, StatusItemVariant, StatusRegion,
};
pub use status_label::{
  StatusLabel, StatusLabelPart, StatusLabelRenderer, StatusLabelSize, StatusLabelState, StatusLabelVariant,
  StatusLabelView,
};
pub use steps::{Step, StepView, Steps, StepsOrientation, StepsPart, StepsRenderer, StepsState, StepsView};
pub use swatch_picker::{
  Swatch, SwatchItem, SwatchPicker, SwatchPickerPart, SwatchPickerRenderer, SwatchPickerState, SwatchPickerView,
};
pub use switch::{Switch, SwitchPart, SwitchRenderer, SwitchState, SwitchView};
pub use table::{
  BodyWindow, CellEdit, CellEditor, CellKey, CellRange, CellValue, ColumnAlign, ColumnFilter, ColumnLayout,
  ColumnMenuLabels, ColumnPin, ColumnPlace, ExportFormat, ExportLabels, ExportScope, FilterLabels, Geometry,
  GridBarLabels, GridCell, GridExport, GridPage, GridQuery, GridRequest, GroupKey, SearchMatches, SortDirection,
  SourceLabels, SourceRow, SummaryKind, SummaryLabels, Table, TableCell, TableColumn, TableCount, TableFilters,
  TableGroup, TableHeader, TablePart, TableRenderer, TableRow, TableSort, TableState, TableSummary, TableTextError,
  TableView, TextMatch, in_tracks, to_csv, to_delimited, to_tsv,
};
pub use table_of_contents::{
  TableOfContents, TableOfContentsEntry, TableOfContentsPart, TableOfContentsRenderer, TableOfContentsState,
  TableOfContentsView,
};
pub use tabs::{Tab, TabEntry, Tabs, TabsOrientation, TabsPart, TabsRenderer, TabsState, TabsVariant, TabsView};
pub use tag::{Tag, TagPart, TagRemoveEvent, TagRenderer, TagShape, TagSize, TagState, TagVariant, TagView};
pub use teaching_tip::{
  TeachingTip, TeachingTipPart, TeachingTipRenderer, TeachingTipState, TeachingTipVariant, TeachingTipView, Tour,
  TourStep,
};
pub use text_box::{Judgment, TextBoxSize, TextBoxState};
pub use textarea::{
  TEXTAREA_MAX_ROWS, TEXTAREA_MIN_ROWS, Textarea, TextareaPart, TextareaRenderer, TextareaSize, TextareaState,
  TextareaView,
};
pub use theme::{
  Declared, Styled, Themed, UiDefinition, current_breakpoint, current_date_locale, current_direction, current_locale,
  current_pointer, current_theme, in_theme, touch_form,
};
pub use time_field::{TimeField, TimeFieldRenderer, TimeFieldView};
pub use time_picker::{
  ColumnKind, TimePicker, TimePickerPart, TimePickerRenderer, TimePickerSize, TimePickerState, TimePickerView,
};
pub use timeline::{
  Timeline, TimelineAlign, TimelineItem, TimelineItemView, TimelineMore, TimelinePart, TimelineRenderer, TimelineSize,
  TimelineState, TimelineVariant, TimelineView,
};
pub(crate) use toast::keyframes as toast_keyframes;
pub use toast::{
  TOAST_DURATION, TOASTS_SHOWN, Toast, ToastAction, ToastId, ToastPart, ToastPosition, ToastRenderer, ToastState,
  ToastVariant, ToastView, Toasts,
};
pub use toggle::{Toggle, TogglePart, ToggleRenderer, ToggleSize, ToggleState, ToggleView};
pub use toggle_group::{
  ToggleGroup, ToggleGroupOrientation, ToggleGroupPart, ToggleGroupRenderer, ToggleGroupSize, ToggleGroupState,
};
pub use toggletip::{Toggletip, ToggletipPart, ToggletipRenderer, ToggletipState, ToggletipView};
pub use token_input::{
  MENTION, Token, TokenInput, TokenInputPart, TokenInputRenderer, TokenInputSize, TokenInputState, TokenInputView,
};
pub use toolbar::{
  Toolbar, ToolbarCommand, ToolbarGroup, ToolbarItem, ToolbarPart, ToolbarRenderer, ToolbarSize, ToolbarSlot,
  ToolbarState, ToolbarVariant, ToolbarView,
};
pub use tooltip::{
  TOOLTIP_DELAY, TOOLTIP_SKIP_DELAY, Tooltip, TooltipPart, TooltipRenderer, TooltipSide, TooltipState, TooltipView,
};
pub use transfer::{Transfer, TransferList, TransferPart, TransferRenderer, TransferState, TransferView};
pub use tray_popover::{
  TrayAction, TrayItem, TrayPopover, TrayPopoverPart, TrayPopoverRenderer, TrayPopoverState, TrayPopoverView,
  TrayStatusVariant, TrayToggle,
};
pub use tree_select::{
  TreeSelect, TreeSelectPart, TreeSelectRenderer, TreeSelectSize, TreeSelectState, TreeSelectView,
};
pub use tree_view::{
  DropPosition, ManySelected, OneSelected, RowSelection, TreeItem, TreeRow, TreeView, TreeViewPart, TreeViewRenderer,
  TreeViewState, TreeViewView,
};
pub use video_player::{
  VIDEO_PLAYER_COMPACT_BELOW, VIDEO_PLAYER_HIDE_AFTER, VIDEO_PLAYER_MINIMAL_BELOW, VIDEO_PLAYER_SEEK_STEP,
  VIDEO_PLAYER_VOLUME_FOLDS_BELOW, VIDEO_PLAYER_VOLUME_STEP, VideoFullscreen, VideoPlayback, VideoPlayer,
  VideoPlayerBar, VideoPlayerMenu, VideoPlayerPart, VideoPlayerRenderer, VideoPlayerSize, VideoPlayerState,
  VideoPlayerTouch, VideoPlayerView,
};
pub use watermark::{
  WATERMARK_ANGLE, WATERMARK_GAP, WATERMARK_OFFSET, WATERMARK_STAGGER, Watermark, WatermarkPart, WatermarkRenderer,
  WatermarkState, WatermarkView,
};
pub use waveform::{Waveform, WaveformPart, WaveformRenderer, WaveformState, WaveformView};
pub use window_chrome::{
  WindowChrome, WindowChromeIcon, WindowChromePart, WindowChromeRenderer, WindowChromeState, WindowChromeView,
  WindowControl, WindowControls, WindowPlatform,
};
pub use window_tabs::{
  WindowTab, WindowTabEntry, WindowTabs, WindowTabsDirtyMark, WindowTabsMenu, WindowTabsOverflow, WindowTabsPart,
  WindowTabsRenderer, WindowTabsState, WindowTabsView,
};
pub use year_picker::{YearPicker, YearPickerRenderer, YearPickerView};

pub use crate::core::PictureError;

/// Gives an enum of names its names: `as_str`, and a conversion into
/// [`Name`], so that a variant, a size, a state or a part of a component is
/// accepted where a name is.
macro_rules! names {
  ($type:ident { $($variant:ident => $name:literal),* $(,)? }) => {
    impl $type {
      pub fn as_str(self) -> &'static str {
        match self {
          $( Self::$variant => $name, )*
        }
      }

      /// Every one of them, in order.
      pub fn all() -> &'static [$type] {
        &[ $( Self::$variant, )* ]
      }

      /// Every one of them as a name and as the Rust that writes it: what a component gives as its
      /// [`Themed::parts`]($crate::ui::Themed::parts) or [`states`]($crate::ui::Themed::states).
      pub fn declared() -> $crate::ui::Declared {
        $crate::ui::Declared::of(
          stringify!($type),
          vec![ $( ($crate::ui::Name::new($name), stringify!($variant)), )* ],
        )
      }
    }

    impl From<$type> for $crate::ui::Name {
      fn from(name: $type) -> Self {
        $crate::ui::Name::new(name.as_str())
      }
    }

    // A name of the design system goes in a signal with DevTools on, as any value an app keeps does: a
    // playground's variant, a setting's size.
    impl $crate::app::component::DevtoolsInspectable for $type {
      fn inspect(&self, formatter: &mut $crate::app::component::DevtoolsFormatter<'_>) {
        formatter.value_debug(&self.as_str());
      }
    }
  };
}
pub(crate) use names;

/// Values of the design system that are no name of a recipe go in a signal with DevTools on too, shown as they are
/// debugged: a shape, an orientation, a position.
macro_rules! inspectable {
  ($($type:ty),* $(,)?) => {
    $(
      impl $crate::app::component::DevtoolsInspectable for $type {
        fn inspect(&self, formatter: &mut $crate::app::component::DevtoolsFormatter<'_>) {
          formatter.value_debug(self);
        }
      }
    )*
  };
}

inspectable!(
  avatar::AvatarShape,
  badge::BadgeShape,
  breadcrumb::BreadcrumbSeparator,
  button::ButtonShape,
  calendar::CalendarChoice,
  event_calendar::EventCalendarForm,
  choice_card::ChoiceCardKind,
  color_picker::ColorFormat,
  color_swatch::ColorSwatchShape,
  input_otp::InputOtpKind,
  kbd::KeyPlatform,
  message_box::MessageBoxRole,
  pagination::PageItem,
  picture::PictureFit,
  picture::PictureShape,
  selection_marquee::Marquee,
  part_style::Length,
  part_style::Opacity,
  part_style::FontFamily,
  part_style::TransitionDuration,
  part_style::TransitionEasing,
  recipe::Interaction,
  skeleton::SkeletonAnimation,
  spinner::SpinnerKind,
  table::SortDirection,
  table::ColumnAlign,
  toast::ToastPosition,
);

/// Every component of the design system a binding builds by name, generated from its own setters
/// (`#[lurq_macros::dynamic_component]`): those whose `new` a binding can give.
#[cfg(feature = "dynamic")]
pub(crate) fn dynamic_intrinsics() -> Vec<crate::dynamic::Intrinsic> {
  [
    <Table<crate::dynamic::DynData, usize>>::dynamic_intrinsic(),
    <DataGrid<crate::dynamic::DynData, usize>>::dynamic_intrinsic(),
    <Calendar<crate::core::Date>>::dynamic_intrinsic(),
    <DateField<crate::core::Date>>::dynamic_intrinsic(),
    <DateField<Option<crate::core::Date>>>::dynamic_intrinsic(),
    <TimeField<crate::core::Time>>::dynamic_intrinsic(),
    <TimeField<Option<crate::core::Time>>>::dynamic_intrinsic(),
    <TimePicker<crate::core::Time>>::dynamic_intrinsic(),
    <TimePicker<Option<crate::core::Time>>>::dynamic_intrinsic(),
    <MonthPicker<crate::core::YearMonth>>::dynamic_intrinsic(),
    <MonthPicker<Option<crate::core::YearMonth>>>::dynamic_intrinsic(),
    <YearPicker<i32>>::dynamic_intrinsic(),
    <YearPicker<Option<i32>>>::dynamic_intrinsic(),
    <ColorField<crate::node::color::Color>>::dynamic_intrinsic(),
    <ColorField<Option<crate::node::color::Color>>>::dynamic_intrinsic(),
    <Rating<f64>>::dynamic_intrinsic(),
    <Rating<Option<f64>>>::dynamic_intrinsic(),
    <ShortcutRecorder<crate::app::Accelerator>>::dynamic_intrinsic(),
    <ShortcutRecorder<Option<crate::app::Accelerator>>>::dynamic_intrinsic(),
    <TreeView<crate::dynamic::DynKey, OneSelected>>::dynamic_intrinsic(),
    <TreeView<crate::dynamic::DynKey, ManySelected>>::dynamic_intrinsic(),
    <TreeSelect<crate::dynamic::DynKey, crate::dynamic::DynKey>>::dynamic_intrinsic(),
    <TreeSelect<crate::dynamic::DynKey, Option<crate::dynamic::DynKey>>>::dynamic_intrinsic(),
    <TreeSelect<crate::dynamic::DynKey, [crate::dynamic::DynKey]>>::dynamic_intrinsic(),
    <Cascader<crate::dynamic::DynKey, crate::dynamic::DynKey>>::dynamic_intrinsic(),
    <Cascader<crate::dynamic::DynKey, Option<crate::dynamic::DynKey>>>::dynamic_intrinsic(),
    <ColumnView<crate::dynamic::DynKey>>::dynamic_intrinsic(),
    <Transfer<crate::dynamic::DynKey>>::dynamic_intrinsic(),
    <SortableList<crate::dynamic::DynKey>>::dynamic_intrinsic(),
    <Timeline<crate::dynamic::DynKey>>::dynamic_intrinsic(),
    <CommandBar<crate::dynamic::DynKey>>::dynamic_intrinsic(),
    <RadioCardGroup<crate::dynamic::DynKey>>::dynamic_intrinsic(),
    <CheckboxCardGroup<crate::dynamic::DynKey>>::dynamic_intrinsic(),
    <EventCalendar<crate::dynamic::DynKey>>::dynamic_intrinsic(),
    <Gallery<usize>>::dynamic_intrinsic(),
    <Gallery<crate::dynamic::DynKey>>::dynamic_intrinsic(),
    <Accordion<crate::dynamic::DynKey, Option<crate::dynamic::DynKey>>>::dynamic_intrinsic(),
    <Accordion<crate::dynamic::DynKey, [crate::dynamic::DynKey]>>::dynamic_intrinsic(),
    <ChipGroup<crate::dynamic::DynKey, crate::dynamic::DynKey>>::dynamic_intrinsic(),
    <ChipGroup<crate::dynamic::DynKey, [crate::dynamic::DynKey]>>::dynamic_intrinsic(),
    <CheckboxGroup<crate::dynamic::DynKey>>::dynamic_intrinsic(),
    <RadioGroup<crate::dynamic::DynKey>>::dynamic_intrinsic(),
    <SegmentedControl<crate::dynamic::DynKey>>::dynamic_intrinsic(),
    <ToggleGroup<crate::dynamic::DynKey, crate::dynamic::DynKey>>::dynamic_intrinsic(),
    <ToggleGroup<crate::dynamic::DynKey, [crate::dynamic::DynKey]>>::dynamic_intrinsic(),
    <Combobox<crate::dynamic::DynKey>>::dynamic_intrinsic(),
    <Combobox<Option<crate::dynamic::DynKey>>>::dynamic_intrinsic(),
    <MultiSelect<crate::dynamic::DynKey>>::dynamic_intrinsic(),
    <Listbox<crate::dynamic::DynKey, crate::dynamic::DynKey>>::dynamic_intrinsic(),
    <Listbox<crate::dynamic::DynKey, Option<crate::dynamic::DynKey>>>::dynamic_intrinsic(),
    <Listbox<crate::dynamic::DynKey, [crate::dynamic::DynKey]>>::dynamic_intrinsic(),
    <DocumentTabs<crate::dynamic::DynKey, crate::dynamic::DynKey>>::dynamic_intrinsic(),
    <DocumentTabs<crate::dynamic::DynKey, Option<crate::dynamic::DynKey>>>::dynamic_intrinsic(),
    <WindowTabs<crate::dynamic::DynKey>>::dynamic_intrinsic(),
    <WindowTabs<Option<crate::dynamic::DynKey>>>::dynamic_intrinsic(),
    <SwatchPicker<crate::node::color::Color>>::dynamic_intrinsic(),
    <SwatchPicker<Option<crate::node::color::Color>>>::dynamic_intrinsic(),
    ActionBar::dynamic_intrinsic(),
    ActionSheet::dynamic_intrinsic(),
    AiLabel::dynamic_intrinsic(),
    Alert::dynamic_intrinsic(),
    AngleSlider::dynamic_intrinsic(),
    #[cfg(feature = "canvas")]
    AreaChart::dynamic_intrinsic(),
    AudioPlayer::dynamic_intrinsic(),
    AudioQueue::dynamic_intrinsic(),
    Avatar::dynamic_intrinsic(),
    AvatarGroup::dynamic_intrinsic(),
    BackToTop::dynamic_intrinsic(),
    Badge::dynamic_intrinsic(),
    Banner::dynamic_intrinsic(),
    #[cfg(feature = "canvas")]
    BarChart::dynamic_intrinsic(),
    BarList::dynamic_intrinsic(),
    Blockquote::dynamic_intrinsic(),
    Breadcrumb::dynamic_intrinsic(),
    BulletedList::dynamic_intrinsic(),
    Button::dynamic_intrinsic(),
    ButtonGroup::dynamic_intrinsic(),
    Callout::dynamic_intrinsic(),
    Card::dynamic_intrinsic(),
    Carousel::dynamic_intrinsic(),
    #[cfg(feature = "canvas")]
    ChartLegend::dynamic_intrinsic(),
    #[cfg(feature = "canvas")]
    ChartTooltip::dynamic_intrinsic(),
    Checkbox::dynamic_intrinsic(),
    CheckboxCard::dynamic_intrinsic(),
    Chip::dynamic_intrinsic(),
    CodeBlock::dynamic_intrinsic(),
    Collapsible::dynamic_intrinsic(),
    ColorPicker::dynamic_intrinsic(),
    ColorSwatch::dynamic_intrinsic(),
    CommandBarCommand::dynamic_intrinsic(),
    CommandPalette::dynamic_intrinsic(),
    ContextMenu::dynamic_intrinsic(),
    DataList::dynamic_intrinsic(),
    DatePicker::dynamic_intrinsic(),
    DateRangePicker::dynamic_intrinsic(),
    Dialog::dynamic_intrinsic(),
    DockLayout::dynamic_intrinsic(),
    Tabs::<crate::dynamic::DynKey>::dynamic_intrinsic(),
    Drawer::dynamic_intrinsic(),
    DropZone::dynamic_intrinsic(),
    Editable::dynamic_intrinsic(),
    EmptyState::dynamic_intrinsic(),
    ErrorSummary::dynamic_intrinsic(),
    ExpandableTile::dynamic_intrinsic(),
    Fab::dynamic_intrinsic(),
    FadingText::dynamic_intrinsic(),
    Field::dynamic_intrinsic(),
    Fieldset::dynamic_intrinsic(),
    FileUpload::dynamic_intrinsic(),
    FindBar::dynamic_intrinsic(),
    FloatingPanel::dynamic_intrinsic(),
    #[cfg(feature = "canvas")]
    Gauge::dynamic_intrinsic(),
    #[cfg(feature = "canvas")]
    Heatmap::dynamic_intrinsic(),
    Highlight::dynamic_intrinsic(),
    HoverCard::dynamic_intrinsic(),
    Icon::dynamic_intrinsic(),
    InfoLabel::dynamic_intrinsic(),
    InlineCode::dynamic_intrinsic(),
    Input::dynamic_intrinsic(),
    InputGroup::dynamic_intrinsic(),
    InputOtp::dynamic_intrinsic(),
    Kbd::dynamic_intrinsic(),
    Lightbox::dynamic_intrinsic(),
    #[cfg(feature = "canvas")]
    LineChart::dynamic_intrinsic(),
    Link::dynamic_intrinsic(),
    LinkPreview::dynamic_intrinsic(),
    List::dynamic_intrinsic(),
    ListItem::dynamic_intrinsic(),
    LoadingOverlay::dynamic_intrinsic(),
    MediaSpeedMenu::dynamic_intrinsic(),
    MediaTime::dynamic_intrinsic(),
    MediaVolume::dynamic_intrinsic(),
    Mentions::dynamic_intrinsic(),
    Menu::dynamic_intrinsic(),
    MenuItem::dynamic_intrinsic(),
    Menubar::dynamic_intrinsic(),
    MessageBox::dynamic_intrinsic(),
    Meter::dynamic_intrinsic(),
    Navbar::dynamic_intrinsic(),
    NavbarBrand::dynamic_intrinsic(),
    NavigationMenu::dynamic_intrinsic(),
    Notification::dynamic_intrinsic(),
    NotificationCenter::dynamic_intrinsic(),
    NumberInput::dynamic_intrinsic(),
    Outcome::dynamic_intrinsic(),
    PageLoader::dynamic_intrinsic(),
    Pagination::dynamic_intrinsic(),
    PanelHeader::dynamic_intrinsic(),
    PasswordInput::dynamic_intrinsic(),
    PathField::dynamic_intrinsic(),
    Persona::dynamic_intrinsic(),
    Picture::dynamic_intrinsic(),
    #[cfg(feature = "canvas")]
    PieChart::dynamic_intrinsic(),
    PlayButton::dynamic_intrinsic(),
    Popconfirm::dynamic_intrinsic(),
    Popover::dynamic_intrinsic(),
    Presence::dynamic_intrinsic(),
    Progress::dynamic_intrinsic(),
    ProgressDialog::dynamic_intrinsic(),
    PropertyGrid::dynamic_intrinsic(),
    QrCode::dynamic_intrinsic(),
    #[cfg(feature = "canvas")]
    RadarChart::dynamic_intrinsic(),
    Radio::dynamic_intrinsic(),
    RadioCard::dynamic_intrinsic(),
    RangeSlider::dynamic_intrinsic(),
    Reveal::dynamic_intrinsic(),
    #[cfg(feature = "markdown")]
    RichTextEditor::dynamic_intrinsic(),
    RingProgress::dynamic_intrinsic(),
    #[cfg(feature = "canvas")]
    ScatterChart::dynamic_intrinsic(),
    ScrollArea::dynamic_intrinsic(),
    SearchField::dynamic_intrinsic(),
    SeekBar::dynamic_intrinsic(),
    SelectionMarquee::dynamic_intrinsic(),
    Separator::dynamic_intrinsic(),
    SettingsCard::dynamic_intrinsic(),
    Sheet::dynamic_intrinsic(),
    Sidebar::dynamic_intrinsic(),
    SidebarHeading::dynamic_intrinsic(),
    SidebarTrigger::dynamic_intrinsic(),
    #[cfg(feature = "canvas")]
    SignaturePad::dynamic_intrinsic(),
    Skeleton::dynamic_intrinsic(),
    Slider::dynamic_intrinsic(),
    #[cfg(feature = "canvas")]
    Sparkline::dynamic_intrinsic(),
    Spinner::dynamic_intrinsic(),
    Splitter::dynamic_intrinsic(),
    StatCard::dynamic_intrinsic(),
    StatusBar::dynamic_intrinsic(),
    StatusLabel::dynamic_intrinsic(),
    Steps::dynamic_intrinsic(),
    Switch::dynamic_intrinsic(),
    TableOfContents::dynamic_intrinsic(),
    Tag::dynamic_intrinsic(),
    TeachingTip::dynamic_intrinsic(),
    Textarea::dynamic_intrinsic(),
    Toast::dynamic_intrinsic(),
    Toggle::dynamic_intrinsic(),
    Toggletip::dynamic_intrinsic(),
    TokenInput::dynamic_intrinsic(),
    Toolbar::dynamic_intrinsic(),
    Tooltip::dynamic_intrinsic(),
    Tour::dynamic_intrinsic(),
    TrayPopover::dynamic_intrinsic(),
    VideoPlayer::dynamic_intrinsic(),
    Watermark::dynamic_intrinsic(),
    Waveform::dynamic_intrinsic(),
    WindowChrome::dynamic_intrinsic(),
  ]
  .into_iter()
  .flatten()
  .collect()
}
/// What of each component of the design system a binding reaches: whether it is built by name, the setters it cannot
/// give yet, and those it is not to give, with why. For the test that tells how much is covered.
#[doc(hidden)]
#[cfg(feature = "dynamic")]
pub fn dynamic_coverage() -> Vec<(&'static str, bool, Vec<&'static str>, Vec<(&'static str, &'static str)>)> {
  [
    (
      "Table",
      <Table<crate::dynamic::DynData, usize>>::dynamic_intrinsic().is_some(),
      <Table<crate::dynamic::DynData, usize>>::dynamic_left_out(),
      <Table<crate::dynamic::DynData, usize>>::dynamic_skipped(),
    ),
    (
      "DataGrid",
      <DataGrid<crate::dynamic::DynData, usize>>::dynamic_intrinsic().is_some(),
      <DataGrid<crate::dynamic::DynData, usize>>::dynamic_left_out(),
      <DataGrid<crate::dynamic::DynData, usize>>::dynamic_skipped(),
    ),
    (
      "Calendar",
      <Calendar<crate::core::Date>>::dynamic_intrinsic().is_some(),
      <Calendar<crate::core::Date>>::dynamic_left_out(),
      <Calendar<crate::core::Date>>::dynamic_skipped(),
    ),
    (
      "DateField",
      <DateField<crate::core::Date>>::dynamic_intrinsic().is_some(),
      <DateField<crate::core::Date>>::dynamic_left_out(),
      <DateField<crate::core::Date>>::dynamic_skipped(),
    ),
    (
      "DateFieldOptional",
      <DateField<Option<crate::core::Date>>>::dynamic_intrinsic().is_some(),
      <DateField<Option<crate::core::Date>>>::dynamic_left_out(),
      <DateField<Option<crate::core::Date>>>::dynamic_skipped(),
    ),
    (
      "TimeField",
      <TimeField<crate::core::Time>>::dynamic_intrinsic().is_some(),
      <TimeField<crate::core::Time>>::dynamic_left_out(),
      <TimeField<crate::core::Time>>::dynamic_skipped(),
    ),
    (
      "TimeFieldOptional",
      <TimeField<Option<crate::core::Time>>>::dynamic_intrinsic().is_some(),
      <TimeField<Option<crate::core::Time>>>::dynamic_left_out(),
      <TimeField<Option<crate::core::Time>>>::dynamic_skipped(),
    ),
    (
      "TimePicker",
      <TimePicker<crate::core::Time>>::dynamic_intrinsic().is_some(),
      <TimePicker<crate::core::Time>>::dynamic_left_out(),
      <TimePicker<crate::core::Time>>::dynamic_skipped(),
    ),
    (
      "TimePickerOptional",
      <TimePicker<Option<crate::core::Time>>>::dynamic_intrinsic().is_some(),
      <TimePicker<Option<crate::core::Time>>>::dynamic_left_out(),
      <TimePicker<Option<crate::core::Time>>>::dynamic_skipped(),
    ),
    (
      "MonthPicker",
      <MonthPicker<crate::core::YearMonth>>::dynamic_intrinsic().is_some(),
      <MonthPicker<crate::core::YearMonth>>::dynamic_left_out(),
      <MonthPicker<crate::core::YearMonth>>::dynamic_skipped(),
    ),
    (
      "MonthPickerOptional",
      <MonthPicker<Option<crate::core::YearMonth>>>::dynamic_intrinsic().is_some(),
      <MonthPicker<Option<crate::core::YearMonth>>>::dynamic_left_out(),
      <MonthPicker<Option<crate::core::YearMonth>>>::dynamic_skipped(),
    ),
    (
      "YearPicker",
      <YearPicker<i32>>::dynamic_intrinsic().is_some(),
      <YearPicker<i32>>::dynamic_left_out(),
      <YearPicker<i32>>::dynamic_skipped(),
    ),
    (
      "YearPickerOptional",
      <YearPicker<Option<i32>>>::dynamic_intrinsic().is_some(),
      <YearPicker<Option<i32>>>::dynamic_left_out(),
      <YearPicker<Option<i32>>>::dynamic_skipped(),
    ),
    (
      "ColorField",
      <ColorField<crate::node::color::Color>>::dynamic_intrinsic().is_some(),
      <ColorField<crate::node::color::Color>>::dynamic_left_out(),
      <ColorField<crate::node::color::Color>>::dynamic_skipped(),
    ),
    (
      "ColorFieldOptional",
      <ColorField<Option<crate::node::color::Color>>>::dynamic_intrinsic().is_some(),
      <ColorField<Option<crate::node::color::Color>>>::dynamic_left_out(),
      <ColorField<Option<crate::node::color::Color>>>::dynamic_skipped(),
    ),
    (
      "Rating",
      <Rating<f64>>::dynamic_intrinsic().is_some(),
      <Rating<f64>>::dynamic_left_out(),
      <Rating<f64>>::dynamic_skipped(),
    ),
    (
      "RatingOptional",
      <Rating<Option<f64>>>::dynamic_intrinsic().is_some(),
      <Rating<Option<f64>>>::dynamic_left_out(),
      <Rating<Option<f64>>>::dynamic_skipped(),
    ),
    (
      "ShortcutRecorder",
      <ShortcutRecorder<crate::app::Accelerator>>::dynamic_intrinsic().is_some(),
      <ShortcutRecorder<crate::app::Accelerator>>::dynamic_left_out(),
      <ShortcutRecorder<crate::app::Accelerator>>::dynamic_skipped(),
    ),
    (
      "ShortcutRecorderOptional",
      <ShortcutRecorder<Option<crate::app::Accelerator>>>::dynamic_intrinsic().is_some(),
      <ShortcutRecorder<Option<crate::app::Accelerator>>>::dynamic_left_out(),
      <ShortcutRecorder<Option<crate::app::Accelerator>>>::dynamic_skipped(),
    ),
    (
      "TreeView",
      <TreeView<crate::dynamic::DynKey, OneSelected>>::dynamic_intrinsic().is_some(),
      <TreeView<crate::dynamic::DynKey, OneSelected>>::dynamic_left_out(),
      <TreeView<crate::dynamic::DynKey, OneSelected>>::dynamic_skipped(),
    ),
    (
      "TreeViewMultiple",
      <TreeView<crate::dynamic::DynKey, ManySelected>>::dynamic_intrinsic().is_some(),
      <TreeView<crate::dynamic::DynKey, ManySelected>>::dynamic_left_out(),
      <TreeView<crate::dynamic::DynKey, ManySelected>>::dynamic_skipped(),
    ),
    (
      "TreeSelect",
      <TreeSelect<crate::dynamic::DynKey, crate::dynamic::DynKey>>::dynamic_intrinsic().is_some(),
      <TreeSelect<crate::dynamic::DynKey, crate::dynamic::DynKey>>::dynamic_left_out(),
      <TreeSelect<crate::dynamic::DynKey, crate::dynamic::DynKey>>::dynamic_skipped(),
    ),
    (
      "TreeSelectOptional",
      <TreeSelect<crate::dynamic::DynKey, Option<crate::dynamic::DynKey>>>::dynamic_intrinsic().is_some(),
      <TreeSelect<crate::dynamic::DynKey, Option<crate::dynamic::DynKey>>>::dynamic_left_out(),
      <TreeSelect<crate::dynamic::DynKey, Option<crate::dynamic::DynKey>>>::dynamic_skipped(),
    ),
    (
      "TreeSelectMultiple",
      <TreeSelect<crate::dynamic::DynKey, [crate::dynamic::DynKey]>>::dynamic_intrinsic().is_some(),
      <TreeSelect<crate::dynamic::DynKey, [crate::dynamic::DynKey]>>::dynamic_left_out(),
      <TreeSelect<crate::dynamic::DynKey, [crate::dynamic::DynKey]>>::dynamic_skipped(),
    ),
    (
      "Cascader",
      <Cascader<crate::dynamic::DynKey, crate::dynamic::DynKey>>::dynamic_intrinsic().is_some(),
      <Cascader<crate::dynamic::DynKey, crate::dynamic::DynKey>>::dynamic_left_out(),
      <Cascader<crate::dynamic::DynKey, crate::dynamic::DynKey>>::dynamic_skipped(),
    ),
    (
      "CascaderOptional",
      <Cascader<crate::dynamic::DynKey, Option<crate::dynamic::DynKey>>>::dynamic_intrinsic().is_some(),
      <Cascader<crate::dynamic::DynKey, Option<crate::dynamic::DynKey>>>::dynamic_left_out(),
      <Cascader<crate::dynamic::DynKey, Option<crate::dynamic::DynKey>>>::dynamic_skipped(),
    ),
    (
      "ColumnView",
      <ColumnView<crate::dynamic::DynKey>>::dynamic_intrinsic().is_some(),
      <ColumnView<crate::dynamic::DynKey>>::dynamic_left_out(),
      <ColumnView<crate::dynamic::DynKey>>::dynamic_skipped(),
    ),
    (
      "Transfer",
      <Transfer<crate::dynamic::DynKey>>::dynamic_intrinsic().is_some(),
      <Transfer<crate::dynamic::DynKey>>::dynamic_left_out(),
      <Transfer<crate::dynamic::DynKey>>::dynamic_skipped(),
    ),
    (
      "SortableList",
      <SortableList<crate::dynamic::DynKey>>::dynamic_intrinsic().is_some(),
      <SortableList<crate::dynamic::DynKey>>::dynamic_left_out(),
      <SortableList<crate::dynamic::DynKey>>::dynamic_skipped(),
    ),
    (
      "Timeline",
      <Timeline<crate::dynamic::DynKey>>::dynamic_intrinsic().is_some(),
      <Timeline<crate::dynamic::DynKey>>::dynamic_left_out(),
      <Timeline<crate::dynamic::DynKey>>::dynamic_skipped(),
    ),
    (
      "CommandBar",
      <CommandBar<crate::dynamic::DynKey>>::dynamic_intrinsic().is_some(),
      <CommandBar<crate::dynamic::DynKey>>::dynamic_left_out(),
      <CommandBar<crate::dynamic::DynKey>>::dynamic_skipped(),
    ),
    (
      "RadioCardGroup",
      <RadioCardGroup<crate::dynamic::DynKey>>::dynamic_intrinsic().is_some(),
      <RadioCardGroup<crate::dynamic::DynKey>>::dynamic_left_out(),
      <RadioCardGroup<crate::dynamic::DynKey>>::dynamic_skipped(),
    ),
    (
      "CheckboxCardGroup",
      <CheckboxCardGroup<crate::dynamic::DynKey>>::dynamic_intrinsic().is_some(),
      <CheckboxCardGroup<crate::dynamic::DynKey>>::dynamic_left_out(),
      <CheckboxCardGroup<crate::dynamic::DynKey>>::dynamic_skipped(),
    ),
    (
      "EventCalendar",
      <EventCalendar<crate::dynamic::DynKey>>::dynamic_intrinsic().is_some(),
      <EventCalendar<crate::dynamic::DynKey>>::dynamic_left_out(),
      <EventCalendar<crate::dynamic::DynKey>>::dynamic_skipped(),
    ),
    (
      "Gallery",
      <Gallery<usize>>::dynamic_intrinsic().is_some(),
      <Gallery<usize>>::dynamic_left_out(),
      <Gallery<usize>>::dynamic_skipped(),
    ),
    (
      "GalleryKeyed",
      <Gallery<crate::dynamic::DynKey>>::dynamic_intrinsic().is_some(),
      <Gallery<crate::dynamic::DynKey>>::dynamic_left_out(),
      <Gallery<crate::dynamic::DynKey>>::dynamic_skipped(),
    ),
    (
      "Accordion",
      <Accordion<crate::dynamic::DynKey, Option<crate::dynamic::DynKey>>>::dynamic_intrinsic().is_some(),
      <Accordion<crate::dynamic::DynKey, Option<crate::dynamic::DynKey>>>::dynamic_left_out(),
      <Accordion<crate::dynamic::DynKey, Option<crate::dynamic::DynKey>>>::dynamic_skipped(),
    ),
    (
      "AccordionMultiple",
      <Accordion<crate::dynamic::DynKey, [crate::dynamic::DynKey]>>::dynamic_intrinsic().is_some(),
      <Accordion<crate::dynamic::DynKey, [crate::dynamic::DynKey]>>::dynamic_left_out(),
      <Accordion<crate::dynamic::DynKey, [crate::dynamic::DynKey]>>::dynamic_skipped(),
    ),
    (
      "ChipGroup",
      <ChipGroup<crate::dynamic::DynKey, crate::dynamic::DynKey>>::dynamic_intrinsic().is_some(),
      <ChipGroup<crate::dynamic::DynKey, crate::dynamic::DynKey>>::dynamic_left_out(),
      <ChipGroup<crate::dynamic::DynKey, crate::dynamic::DynKey>>::dynamic_skipped(),
    ),
    (
      "ChipGroupMultiple",
      <ChipGroup<crate::dynamic::DynKey, [crate::dynamic::DynKey]>>::dynamic_intrinsic().is_some(),
      <ChipGroup<crate::dynamic::DynKey, [crate::dynamic::DynKey]>>::dynamic_left_out(),
      <ChipGroup<crate::dynamic::DynKey, [crate::dynamic::DynKey]>>::dynamic_skipped(),
    ),
    (
      "CheckboxGroup",
      <CheckboxGroup<crate::dynamic::DynKey>>::dynamic_intrinsic().is_some(),
      <CheckboxGroup<crate::dynamic::DynKey>>::dynamic_left_out(),
      <CheckboxGroup<crate::dynamic::DynKey>>::dynamic_skipped(),
    ),
    (
      "RadioGroup",
      <RadioGroup<crate::dynamic::DynKey>>::dynamic_intrinsic().is_some(),
      <RadioGroup<crate::dynamic::DynKey>>::dynamic_left_out(),
      <RadioGroup<crate::dynamic::DynKey>>::dynamic_skipped(),
    ),
    (
      "SegmentedControl",
      <SegmentedControl<crate::dynamic::DynKey>>::dynamic_intrinsic().is_some(),
      <SegmentedControl<crate::dynamic::DynKey>>::dynamic_left_out(),
      <SegmentedControl<crate::dynamic::DynKey>>::dynamic_skipped(),
    ),
    (
      "ToggleGroup",
      <ToggleGroup<crate::dynamic::DynKey, crate::dynamic::DynKey>>::dynamic_intrinsic().is_some(),
      <ToggleGroup<crate::dynamic::DynKey, crate::dynamic::DynKey>>::dynamic_left_out(),
      <ToggleGroup<crate::dynamic::DynKey, crate::dynamic::DynKey>>::dynamic_skipped(),
    ),
    (
      "ToggleGroupMultiple",
      <ToggleGroup<crate::dynamic::DynKey, [crate::dynamic::DynKey]>>::dynamic_intrinsic().is_some(),
      <ToggleGroup<crate::dynamic::DynKey, [crate::dynamic::DynKey]>>::dynamic_left_out(),
      <ToggleGroup<crate::dynamic::DynKey, [crate::dynamic::DynKey]>>::dynamic_skipped(),
    ),
    (
      "Combobox",
      <Combobox<crate::dynamic::DynKey>>::dynamic_intrinsic().is_some(),
      <Combobox<crate::dynamic::DynKey>>::dynamic_left_out(),
      <Combobox<crate::dynamic::DynKey>>::dynamic_skipped(),
    ),
    (
      "ComboboxOptional",
      <Combobox<Option<crate::dynamic::DynKey>>>::dynamic_intrinsic().is_some(),
      <Combobox<Option<crate::dynamic::DynKey>>>::dynamic_left_out(),
      <Combobox<Option<crate::dynamic::DynKey>>>::dynamic_skipped(),
    ),
    (
      "MultiSelect",
      <MultiSelect<crate::dynamic::DynKey>>::dynamic_intrinsic().is_some(),
      <MultiSelect<crate::dynamic::DynKey>>::dynamic_left_out(),
      <MultiSelect<crate::dynamic::DynKey>>::dynamic_skipped(),
    ),
    (
      "Listbox",
      <Listbox<crate::dynamic::DynKey, crate::dynamic::DynKey>>::dynamic_intrinsic().is_some(),
      <Listbox<crate::dynamic::DynKey, crate::dynamic::DynKey>>::dynamic_left_out(),
      <Listbox<crate::dynamic::DynKey, crate::dynamic::DynKey>>::dynamic_skipped(),
    ),
    (
      "ListboxOptional",
      <Listbox<crate::dynamic::DynKey, Option<crate::dynamic::DynKey>>>::dynamic_intrinsic().is_some(),
      <Listbox<crate::dynamic::DynKey, Option<crate::dynamic::DynKey>>>::dynamic_left_out(),
      <Listbox<crate::dynamic::DynKey, Option<crate::dynamic::DynKey>>>::dynamic_skipped(),
    ),
    (
      "ListboxMultiple",
      <Listbox<crate::dynamic::DynKey, [crate::dynamic::DynKey]>>::dynamic_intrinsic().is_some(),
      <Listbox<crate::dynamic::DynKey, [crate::dynamic::DynKey]>>::dynamic_left_out(),
      <Listbox<crate::dynamic::DynKey, [crate::dynamic::DynKey]>>::dynamic_skipped(),
    ),
    (
      "DocumentTabs",
      <DocumentTabs<crate::dynamic::DynKey, crate::dynamic::DynKey>>::dynamic_intrinsic().is_some(),
      <DocumentTabs<crate::dynamic::DynKey, crate::dynamic::DynKey>>::dynamic_left_out(),
      <DocumentTabs<crate::dynamic::DynKey, crate::dynamic::DynKey>>::dynamic_skipped(),
    ),
    (
      "DocumentTabsOptional",
      <DocumentTabs<crate::dynamic::DynKey, Option<crate::dynamic::DynKey>>>::dynamic_intrinsic().is_some(),
      <DocumentTabs<crate::dynamic::DynKey, Option<crate::dynamic::DynKey>>>::dynamic_left_out(),
      <DocumentTabs<crate::dynamic::DynKey, Option<crate::dynamic::DynKey>>>::dynamic_skipped(),
    ),
    (
      "WindowTabs",
      <WindowTabs<crate::dynamic::DynKey>>::dynamic_intrinsic().is_some(),
      <WindowTabs<crate::dynamic::DynKey>>::dynamic_left_out(),
      <WindowTabs<crate::dynamic::DynKey>>::dynamic_skipped(),
    ),
    (
      "WindowTabsOptional",
      <WindowTabs<Option<crate::dynamic::DynKey>>>::dynamic_intrinsic().is_some(),
      <WindowTabs<Option<crate::dynamic::DynKey>>>::dynamic_left_out(),
      <WindowTabs<Option<crate::dynamic::DynKey>>>::dynamic_skipped(),
    ),
    (
      "SwatchPicker",
      <SwatchPicker<crate::node::color::Color>>::dynamic_intrinsic().is_some(),
      <SwatchPicker<crate::node::color::Color>>::dynamic_left_out(),
      <SwatchPicker<crate::node::color::Color>>::dynamic_skipped(),
    ),
    (
      "SwatchPickerOptional",
      <SwatchPicker<Option<crate::node::color::Color>>>::dynamic_intrinsic().is_some(),
      <SwatchPicker<Option<crate::node::color::Color>>>::dynamic_left_out(),
      <SwatchPicker<Option<crate::node::color::Color>>>::dynamic_skipped(),
    ),
    (
      "ActionBar",
      ActionBar::dynamic_intrinsic().is_some(),
      ActionBar::dynamic_left_out(),
      ActionBar::dynamic_skipped(),
    ),
    (
      "ActionSheet",
      ActionSheet::dynamic_intrinsic().is_some(),
      ActionSheet::dynamic_left_out(),
      ActionSheet::dynamic_skipped(),
    ),
    (
      "AiLabel",
      AiLabel::dynamic_intrinsic().is_some(),
      AiLabel::dynamic_left_out(),
      AiLabel::dynamic_skipped(),
    ),
    (
      "Alert",
      Alert::dynamic_intrinsic().is_some(),
      Alert::dynamic_left_out(),
      Alert::dynamic_skipped(),
    ),
    (
      "AngleSlider",
      AngleSlider::dynamic_intrinsic().is_some(),
      AngleSlider::dynamic_left_out(),
      AngleSlider::dynamic_skipped(),
    ),
    #[cfg(feature = "canvas")]
    (
      "AreaChart",
      AreaChart::dynamic_intrinsic().is_some(),
      AreaChart::dynamic_left_out(),
      AreaChart::dynamic_skipped(),
    ),
    (
      "AudioPlayer",
      AudioPlayer::dynamic_intrinsic().is_some(),
      AudioPlayer::dynamic_left_out(),
      AudioPlayer::dynamic_skipped(),
    ),
    (
      "AudioQueue",
      AudioQueue::dynamic_intrinsic().is_some(),
      AudioQueue::dynamic_left_out(),
      AudioQueue::dynamic_skipped(),
    ),
    (
      "Avatar",
      Avatar::dynamic_intrinsic().is_some(),
      Avatar::dynamic_left_out(),
      Avatar::dynamic_skipped(),
    ),
    (
      "AvatarGroup",
      AvatarGroup::dynamic_intrinsic().is_some(),
      AvatarGroup::dynamic_left_out(),
      AvatarGroup::dynamic_skipped(),
    ),
    (
      "BackToTop",
      BackToTop::dynamic_intrinsic().is_some(),
      BackToTop::dynamic_left_out(),
      BackToTop::dynamic_skipped(),
    ),
    (
      "Badge",
      Badge::dynamic_intrinsic().is_some(),
      Badge::dynamic_left_out(),
      Badge::dynamic_skipped(),
    ),
    (
      "Banner",
      Banner::dynamic_intrinsic().is_some(),
      Banner::dynamic_left_out(),
      Banner::dynamic_skipped(),
    ),
    #[cfg(feature = "canvas")]
    (
      "BarChart",
      BarChart::dynamic_intrinsic().is_some(),
      BarChart::dynamic_left_out(),
      BarChart::dynamic_skipped(),
    ),
    (
      "BarList",
      BarList::dynamic_intrinsic().is_some(),
      BarList::dynamic_left_out(),
      BarList::dynamic_skipped(),
    ),
    (
      "Blockquote",
      Blockquote::dynamic_intrinsic().is_some(),
      Blockquote::dynamic_left_out(),
      Blockquote::dynamic_skipped(),
    ),
    (
      "Breadcrumb",
      Breadcrumb::dynamic_intrinsic().is_some(),
      Breadcrumb::dynamic_left_out(),
      Breadcrumb::dynamic_skipped(),
    ),
    (
      "BulletedList",
      BulletedList::dynamic_intrinsic().is_some(),
      BulletedList::dynamic_left_out(),
      BulletedList::dynamic_skipped(),
    ),
    (
      "Button",
      Button::dynamic_intrinsic().is_some(),
      Button::dynamic_left_out(),
      Button::dynamic_skipped(),
    ),
    (
      "ButtonGroup",
      ButtonGroup::dynamic_intrinsic().is_some(),
      ButtonGroup::dynamic_left_out(),
      ButtonGroup::dynamic_skipped(),
    ),
    (
      "Callout",
      Callout::dynamic_intrinsic().is_some(),
      Callout::dynamic_left_out(),
      Callout::dynamic_skipped(),
    ),
    (
      "Card",
      Card::dynamic_intrinsic().is_some(),
      Card::dynamic_left_out(),
      Card::dynamic_skipped(),
    ),
    (
      "Carousel",
      Carousel::dynamic_intrinsic().is_some(),
      Carousel::dynamic_left_out(),
      Carousel::dynamic_skipped(),
    ),
    #[cfg(feature = "canvas")]
    (
      "ChartLegend",
      ChartLegend::dynamic_intrinsic().is_some(),
      ChartLegend::dynamic_left_out(),
      ChartLegend::dynamic_skipped(),
    ),
    #[cfg(feature = "canvas")]
    (
      "ChartTooltip",
      ChartTooltip::dynamic_intrinsic().is_some(),
      ChartTooltip::dynamic_left_out(),
      ChartTooltip::dynamic_skipped(),
    ),
    (
      "Checkbox",
      Checkbox::dynamic_intrinsic().is_some(),
      Checkbox::dynamic_left_out(),
      Checkbox::dynamic_skipped(),
    ),
    (
      "CheckboxCard",
      CheckboxCard::dynamic_intrinsic().is_some(),
      CheckboxCard::dynamic_left_out(),
      CheckboxCard::dynamic_skipped(),
    ),
    (
      "Chip",
      Chip::dynamic_intrinsic().is_some(),
      Chip::dynamic_left_out(),
      Chip::dynamic_skipped(),
    ),
    (
      "CodeBlock",
      CodeBlock::dynamic_intrinsic().is_some(),
      CodeBlock::dynamic_left_out(),
      CodeBlock::dynamic_skipped(),
    ),
    (
      "Collapsible",
      Collapsible::dynamic_intrinsic().is_some(),
      Collapsible::dynamic_left_out(),
      Collapsible::dynamic_skipped(),
    ),
    (
      "ColorPicker",
      ColorPicker::dynamic_intrinsic().is_some(),
      ColorPicker::dynamic_left_out(),
      ColorPicker::dynamic_skipped(),
    ),
    (
      "ColorSwatch",
      ColorSwatch::dynamic_intrinsic().is_some(),
      ColorSwatch::dynamic_left_out(),
      ColorSwatch::dynamic_skipped(),
    ),
    (
      "CommandBarCommand",
      CommandBarCommand::dynamic_intrinsic().is_some(),
      CommandBarCommand::dynamic_left_out(),
      CommandBarCommand::dynamic_skipped(),
    ),
    (
      "CommandPalette",
      CommandPalette::dynamic_intrinsic().is_some(),
      CommandPalette::dynamic_left_out(),
      CommandPalette::dynamic_skipped(),
    ),
    (
      "ContextMenu",
      ContextMenu::dynamic_intrinsic().is_some(),
      ContextMenu::dynamic_left_out(),
      ContextMenu::dynamic_skipped(),
    ),
    (
      "DataList",
      DataList::dynamic_intrinsic().is_some(),
      DataList::dynamic_left_out(),
      DataList::dynamic_skipped(),
    ),
    (
      "DatePicker",
      DatePicker::dynamic_intrinsic().is_some(),
      DatePicker::dynamic_left_out(),
      DatePicker::dynamic_skipped(),
    ),
    (
      "DateRangePicker",
      DateRangePicker::dynamic_intrinsic().is_some(),
      DateRangePicker::dynamic_left_out(),
      DateRangePicker::dynamic_skipped(),
    ),
    (
      "Dialog",
      Dialog::dynamic_intrinsic().is_some(),
      Dialog::dynamic_left_out(),
      Dialog::dynamic_skipped(),
    ),
    (
      "Tabs",
      Tabs::<crate::dynamic::DynKey>::dynamic_intrinsic().is_some(),
      Tabs::<crate::dynamic::DynKey>::dynamic_left_out(),
      Tabs::<crate::dynamic::DynKey>::dynamic_skipped(),
    ),
    (
      "DockLayout",
      DockLayout::dynamic_intrinsic().is_some(),
      DockLayout::dynamic_left_out(),
      DockLayout::dynamic_skipped(),
    ),
    (
      "Drawer",
      Drawer::dynamic_intrinsic().is_some(),
      Drawer::dynamic_left_out(),
      Drawer::dynamic_skipped(),
    ),
    (
      "DropZone",
      DropZone::dynamic_intrinsic().is_some(),
      DropZone::dynamic_left_out(),
      DropZone::dynamic_skipped(),
    ),
    (
      "Editable",
      Editable::dynamic_intrinsic().is_some(),
      Editable::dynamic_left_out(),
      Editable::dynamic_skipped(),
    ),
    (
      "EmptyState",
      EmptyState::dynamic_intrinsic().is_some(),
      EmptyState::dynamic_left_out(),
      EmptyState::dynamic_skipped(),
    ),
    (
      "ErrorSummary",
      ErrorSummary::dynamic_intrinsic().is_some(),
      ErrorSummary::dynamic_left_out(),
      ErrorSummary::dynamic_skipped(),
    ),
    (
      "ExpandableTile",
      ExpandableTile::dynamic_intrinsic().is_some(),
      ExpandableTile::dynamic_left_out(),
      ExpandableTile::dynamic_skipped(),
    ),
    (
      "Fab",
      Fab::dynamic_intrinsic().is_some(),
      Fab::dynamic_left_out(),
      Fab::dynamic_skipped(),
    ),
    (
      "FadingText",
      FadingText::dynamic_intrinsic().is_some(),
      FadingText::dynamic_left_out(),
      FadingText::dynamic_skipped(),
    ),
    (
      "Field",
      Field::dynamic_intrinsic().is_some(),
      Field::dynamic_left_out(),
      Field::dynamic_skipped(),
    ),
    (
      "Fieldset",
      Fieldset::dynamic_intrinsic().is_some(),
      Fieldset::dynamic_left_out(),
      Fieldset::dynamic_skipped(),
    ),
    (
      "FileUpload",
      FileUpload::dynamic_intrinsic().is_some(),
      FileUpload::dynamic_left_out(),
      FileUpload::dynamic_skipped(),
    ),
    (
      "FindBar",
      FindBar::dynamic_intrinsic().is_some(),
      FindBar::dynamic_left_out(),
      FindBar::dynamic_skipped(),
    ),
    (
      "FloatingPanel",
      FloatingPanel::dynamic_intrinsic().is_some(),
      FloatingPanel::dynamic_left_out(),
      FloatingPanel::dynamic_skipped(),
    ),
    #[cfg(feature = "canvas")]
    (
      "Gauge",
      Gauge::dynamic_intrinsic().is_some(),
      Gauge::dynamic_left_out(),
      Gauge::dynamic_skipped(),
    ),
    #[cfg(feature = "canvas")]
    (
      "Heatmap",
      Heatmap::dynamic_intrinsic().is_some(),
      Heatmap::dynamic_left_out(),
      Heatmap::dynamic_skipped(),
    ),
    (
      "Highlight",
      Highlight::dynamic_intrinsic().is_some(),
      Highlight::dynamic_left_out(),
      Highlight::dynamic_skipped(),
    ),
    (
      "HoverCard",
      HoverCard::dynamic_intrinsic().is_some(),
      HoverCard::dynamic_left_out(),
      HoverCard::dynamic_skipped(),
    ),
    (
      "Icon",
      Icon::dynamic_intrinsic().is_some(),
      Icon::dynamic_left_out(),
      Icon::dynamic_skipped(),
    ),
    (
      "InfoLabel",
      InfoLabel::dynamic_intrinsic().is_some(),
      InfoLabel::dynamic_left_out(),
      InfoLabel::dynamic_skipped(),
    ),
    (
      "InlineCode",
      InlineCode::dynamic_intrinsic().is_some(),
      InlineCode::dynamic_left_out(),
      InlineCode::dynamic_skipped(),
    ),
    (
      "Input",
      Input::dynamic_intrinsic().is_some(),
      Input::dynamic_left_out(),
      Input::dynamic_skipped(),
    ),
    (
      "InputGroup",
      InputGroup::dynamic_intrinsic().is_some(),
      InputGroup::dynamic_left_out(),
      InputGroup::dynamic_skipped(),
    ),
    (
      "InputOtp",
      InputOtp::dynamic_intrinsic().is_some(),
      InputOtp::dynamic_left_out(),
      InputOtp::dynamic_skipped(),
    ),
    (
      "Kbd",
      Kbd::dynamic_intrinsic().is_some(),
      Kbd::dynamic_left_out(),
      Kbd::dynamic_skipped(),
    ),
    (
      "Lightbox",
      Lightbox::dynamic_intrinsic().is_some(),
      Lightbox::dynamic_left_out(),
      Lightbox::dynamic_skipped(),
    ),
    #[cfg(feature = "canvas")]
    (
      "LineChart",
      LineChart::dynamic_intrinsic().is_some(),
      LineChart::dynamic_left_out(),
      LineChart::dynamic_skipped(),
    ),
    (
      "Link",
      Link::dynamic_intrinsic().is_some(),
      Link::dynamic_left_out(),
      Link::dynamic_skipped(),
    ),
    (
      "LinkPreview",
      LinkPreview::dynamic_intrinsic().is_some(),
      LinkPreview::dynamic_left_out(),
      LinkPreview::dynamic_skipped(),
    ),
    (
      "List",
      List::dynamic_intrinsic().is_some(),
      List::dynamic_left_out(),
      List::dynamic_skipped(),
    ),
    (
      "ListItem",
      ListItem::dynamic_intrinsic().is_some(),
      ListItem::dynamic_left_out(),
      ListItem::dynamic_skipped(),
    ),
    (
      "LoadingOverlay",
      LoadingOverlay::dynamic_intrinsic().is_some(),
      LoadingOverlay::dynamic_left_out(),
      LoadingOverlay::dynamic_skipped(),
    ),
    (
      "MediaSpeedMenu",
      MediaSpeedMenu::dynamic_intrinsic().is_some(),
      MediaSpeedMenu::dynamic_left_out(),
      MediaSpeedMenu::dynamic_skipped(),
    ),
    (
      "MediaTime",
      MediaTime::dynamic_intrinsic().is_some(),
      MediaTime::dynamic_left_out(),
      MediaTime::dynamic_skipped(),
    ),
    (
      "MediaVolume",
      MediaVolume::dynamic_intrinsic().is_some(),
      MediaVolume::dynamic_left_out(),
      MediaVolume::dynamic_skipped(),
    ),
    (
      "Mentions",
      Mentions::dynamic_intrinsic().is_some(),
      Mentions::dynamic_left_out(),
      Mentions::dynamic_skipped(),
    ),
    (
      "Menu",
      Menu::dynamic_intrinsic().is_some(),
      Menu::dynamic_left_out(),
      Menu::dynamic_skipped(),
    ),
    (
      "MenuItem",
      MenuItem::dynamic_intrinsic().is_some(),
      MenuItem::dynamic_left_out(),
      MenuItem::dynamic_skipped(),
    ),
    (
      "Menubar",
      Menubar::dynamic_intrinsic().is_some(),
      Menubar::dynamic_left_out(),
      Menubar::dynamic_skipped(),
    ),
    (
      "MessageBox",
      MessageBox::dynamic_intrinsic().is_some(),
      MessageBox::dynamic_left_out(),
      MessageBox::dynamic_skipped(),
    ),
    (
      "Meter",
      Meter::dynamic_intrinsic().is_some(),
      Meter::dynamic_left_out(),
      Meter::dynamic_skipped(),
    ),
    (
      "Navbar",
      Navbar::dynamic_intrinsic().is_some(),
      Navbar::dynamic_left_out(),
      Navbar::dynamic_skipped(),
    ),
    (
      "NavbarBrand",
      NavbarBrand::dynamic_intrinsic().is_some(),
      NavbarBrand::dynamic_left_out(),
      NavbarBrand::dynamic_skipped(),
    ),
    (
      "NavigationMenu",
      NavigationMenu::dynamic_intrinsic().is_some(),
      NavigationMenu::dynamic_left_out(),
      NavigationMenu::dynamic_skipped(),
    ),
    (
      "Notification",
      Notification::dynamic_intrinsic().is_some(),
      Notification::dynamic_left_out(),
      Notification::dynamic_skipped(),
    ),
    (
      "NotificationCenter",
      NotificationCenter::dynamic_intrinsic().is_some(),
      NotificationCenter::dynamic_left_out(),
      NotificationCenter::dynamic_skipped(),
    ),
    (
      "NumberInput",
      NumberInput::dynamic_intrinsic().is_some(),
      NumberInput::dynamic_left_out(),
      NumberInput::dynamic_skipped(),
    ),
    (
      "Outcome",
      Outcome::dynamic_intrinsic().is_some(),
      Outcome::dynamic_left_out(),
      Outcome::dynamic_skipped(),
    ),
    (
      "PageLoader",
      PageLoader::dynamic_intrinsic().is_some(),
      PageLoader::dynamic_left_out(),
      PageLoader::dynamic_skipped(),
    ),
    (
      "Pagination",
      Pagination::dynamic_intrinsic().is_some(),
      Pagination::dynamic_left_out(),
      Pagination::dynamic_skipped(),
    ),
    (
      "PanelHeader",
      PanelHeader::dynamic_intrinsic().is_some(),
      PanelHeader::dynamic_left_out(),
      PanelHeader::dynamic_skipped(),
    ),
    (
      "PasswordInput",
      PasswordInput::dynamic_intrinsic().is_some(),
      PasswordInput::dynamic_left_out(),
      PasswordInput::dynamic_skipped(),
    ),
    (
      "PathField",
      PathField::dynamic_intrinsic().is_some(),
      PathField::dynamic_left_out(),
      PathField::dynamic_skipped(),
    ),
    (
      "Persona",
      Persona::dynamic_intrinsic().is_some(),
      Persona::dynamic_left_out(),
      Persona::dynamic_skipped(),
    ),
    (
      "Picture",
      Picture::dynamic_intrinsic().is_some(),
      Picture::dynamic_left_out(),
      Picture::dynamic_skipped(),
    ),
    #[cfg(feature = "canvas")]
    (
      "PieChart",
      PieChart::dynamic_intrinsic().is_some(),
      PieChart::dynamic_left_out(),
      PieChart::dynamic_skipped(),
    ),
    (
      "PlayButton",
      PlayButton::dynamic_intrinsic().is_some(),
      PlayButton::dynamic_left_out(),
      PlayButton::dynamic_skipped(),
    ),
    (
      "Popconfirm",
      Popconfirm::dynamic_intrinsic().is_some(),
      Popconfirm::dynamic_left_out(),
      Popconfirm::dynamic_skipped(),
    ),
    (
      "Popover",
      Popover::dynamic_intrinsic().is_some(),
      Popover::dynamic_left_out(),
      Popover::dynamic_skipped(),
    ),
    (
      "Presence",
      Presence::dynamic_intrinsic().is_some(),
      Presence::dynamic_left_out(),
      Presence::dynamic_skipped(),
    ),
    (
      "Progress",
      Progress::dynamic_intrinsic().is_some(),
      Progress::dynamic_left_out(),
      Progress::dynamic_skipped(),
    ),
    (
      "ProgressDialog",
      ProgressDialog::dynamic_intrinsic().is_some(),
      ProgressDialog::dynamic_left_out(),
      ProgressDialog::dynamic_skipped(),
    ),
    (
      "PropertyGrid",
      PropertyGrid::dynamic_intrinsic().is_some(),
      PropertyGrid::dynamic_left_out(),
      PropertyGrid::dynamic_skipped(),
    ),
    (
      "QrCode",
      QrCode::dynamic_intrinsic().is_some(),
      QrCode::dynamic_left_out(),
      QrCode::dynamic_skipped(),
    ),
    #[cfg(feature = "canvas")]
    (
      "RadarChart",
      RadarChart::dynamic_intrinsic().is_some(),
      RadarChart::dynamic_left_out(),
      RadarChart::dynamic_skipped(),
    ),
    (
      "Radio",
      Radio::dynamic_intrinsic().is_some(),
      Radio::dynamic_left_out(),
      Radio::dynamic_skipped(),
    ),
    (
      "RadioCard",
      RadioCard::dynamic_intrinsic().is_some(),
      RadioCard::dynamic_left_out(),
      RadioCard::dynamic_skipped(),
    ),
    (
      "RangeSlider",
      RangeSlider::dynamic_intrinsic().is_some(),
      RangeSlider::dynamic_left_out(),
      RangeSlider::dynamic_skipped(),
    ),
    (
      "Reveal",
      Reveal::dynamic_intrinsic().is_some(),
      Reveal::dynamic_left_out(),
      Reveal::dynamic_skipped(),
    ),
    #[cfg(feature = "markdown")]
    (
      "RichTextEditor",
      RichTextEditor::dynamic_intrinsic().is_some(),
      RichTextEditor::dynamic_left_out(),
      RichTextEditor::dynamic_skipped(),
    ),
    (
      "RingProgress",
      RingProgress::dynamic_intrinsic().is_some(),
      RingProgress::dynamic_left_out(),
      RingProgress::dynamic_skipped(),
    ),
    #[cfg(feature = "canvas")]
    (
      "ScatterChart",
      ScatterChart::dynamic_intrinsic().is_some(),
      ScatterChart::dynamic_left_out(),
      ScatterChart::dynamic_skipped(),
    ),
    (
      "ScrollArea",
      ScrollArea::dynamic_intrinsic().is_some(),
      ScrollArea::dynamic_left_out(),
      ScrollArea::dynamic_skipped(),
    ),
    (
      "SearchField",
      SearchField::dynamic_intrinsic().is_some(),
      SearchField::dynamic_left_out(),
      SearchField::dynamic_skipped(),
    ),
    (
      "SeekBar",
      SeekBar::dynamic_intrinsic().is_some(),
      SeekBar::dynamic_left_out(),
      SeekBar::dynamic_skipped(),
    ),
    (
      "SelectionMarquee",
      SelectionMarquee::dynamic_intrinsic().is_some(),
      SelectionMarquee::dynamic_left_out(),
      SelectionMarquee::dynamic_skipped(),
    ),
    (
      "Separator",
      Separator::dynamic_intrinsic().is_some(),
      Separator::dynamic_left_out(),
      Separator::dynamic_skipped(),
    ),
    (
      "SettingsCard",
      SettingsCard::dynamic_intrinsic().is_some(),
      SettingsCard::dynamic_left_out(),
      SettingsCard::dynamic_skipped(),
    ),
    (
      "Sheet",
      Sheet::dynamic_intrinsic().is_some(),
      Sheet::dynamic_left_out(),
      Sheet::dynamic_skipped(),
    ),
    (
      "Sidebar",
      Sidebar::dynamic_intrinsic().is_some(),
      Sidebar::dynamic_left_out(),
      Sidebar::dynamic_skipped(),
    ),
    (
      "SidebarHeading",
      SidebarHeading::dynamic_intrinsic().is_some(),
      SidebarHeading::dynamic_left_out(),
      SidebarHeading::dynamic_skipped(),
    ),
    (
      "SidebarTrigger",
      SidebarTrigger::dynamic_intrinsic().is_some(),
      SidebarTrigger::dynamic_left_out(),
      SidebarTrigger::dynamic_skipped(),
    ),
    #[cfg(feature = "canvas")]
    (
      "SignaturePad",
      SignaturePad::dynamic_intrinsic().is_some(),
      SignaturePad::dynamic_left_out(),
      SignaturePad::dynamic_skipped(),
    ),
    (
      "Skeleton",
      Skeleton::dynamic_intrinsic().is_some(),
      Skeleton::dynamic_left_out(),
      Skeleton::dynamic_skipped(),
    ),
    (
      "Slider",
      Slider::dynamic_intrinsic().is_some(),
      Slider::dynamic_left_out(),
      Slider::dynamic_skipped(),
    ),
    #[cfg(feature = "canvas")]
    (
      "Sparkline",
      Sparkline::dynamic_intrinsic().is_some(),
      Sparkline::dynamic_left_out(),
      Sparkline::dynamic_skipped(),
    ),
    (
      "Spinner",
      Spinner::dynamic_intrinsic().is_some(),
      Spinner::dynamic_left_out(),
      Spinner::dynamic_skipped(),
    ),
    (
      "Splitter",
      Splitter::dynamic_intrinsic().is_some(),
      Splitter::dynamic_left_out(),
      Splitter::dynamic_skipped(),
    ),
    (
      "StatCard",
      StatCard::dynamic_intrinsic().is_some(),
      StatCard::dynamic_left_out(),
      StatCard::dynamic_skipped(),
    ),
    (
      "StatusBar",
      StatusBar::dynamic_intrinsic().is_some(),
      StatusBar::dynamic_left_out(),
      StatusBar::dynamic_skipped(),
    ),
    (
      "StatusLabel",
      StatusLabel::dynamic_intrinsic().is_some(),
      StatusLabel::dynamic_left_out(),
      StatusLabel::dynamic_skipped(),
    ),
    (
      "Steps",
      Steps::dynamic_intrinsic().is_some(),
      Steps::dynamic_left_out(),
      Steps::dynamic_skipped(),
    ),
    (
      "Switch",
      Switch::dynamic_intrinsic().is_some(),
      Switch::dynamic_left_out(),
      Switch::dynamic_skipped(),
    ),
    (
      "TableOfContents",
      TableOfContents::dynamic_intrinsic().is_some(),
      TableOfContents::dynamic_left_out(),
      TableOfContents::dynamic_skipped(),
    ),
    (
      "Tag",
      Tag::dynamic_intrinsic().is_some(),
      Tag::dynamic_left_out(),
      Tag::dynamic_skipped(),
    ),
    (
      "TeachingTip",
      TeachingTip::dynamic_intrinsic().is_some(),
      TeachingTip::dynamic_left_out(),
      TeachingTip::dynamic_skipped(),
    ),
    (
      "Textarea",
      Textarea::dynamic_intrinsic().is_some(),
      Textarea::dynamic_left_out(),
      Textarea::dynamic_skipped(),
    ),
    (
      "Toast",
      Toast::dynamic_intrinsic().is_some(),
      Toast::dynamic_left_out(),
      Toast::dynamic_skipped(),
    ),
    (
      "Toggle",
      Toggle::dynamic_intrinsic().is_some(),
      Toggle::dynamic_left_out(),
      Toggle::dynamic_skipped(),
    ),
    (
      "Toggletip",
      Toggletip::dynamic_intrinsic().is_some(),
      Toggletip::dynamic_left_out(),
      Toggletip::dynamic_skipped(),
    ),
    (
      "TokenInput",
      TokenInput::dynamic_intrinsic().is_some(),
      TokenInput::dynamic_left_out(),
      TokenInput::dynamic_skipped(),
    ),
    (
      "Toolbar",
      Toolbar::dynamic_intrinsic().is_some(),
      Toolbar::dynamic_left_out(),
      Toolbar::dynamic_skipped(),
    ),
    (
      "Tooltip",
      Tooltip::dynamic_intrinsic().is_some(),
      Tooltip::dynamic_left_out(),
      Tooltip::dynamic_skipped(),
    ),
    (
      "Tour",
      Tour::dynamic_intrinsic().is_some(),
      Tour::dynamic_left_out(),
      Tour::dynamic_skipped(),
    ),
    (
      "TrayPopover",
      TrayPopover::dynamic_intrinsic().is_some(),
      TrayPopover::dynamic_left_out(),
      TrayPopover::dynamic_skipped(),
    ),
    (
      "VideoPlayer",
      VideoPlayer::dynamic_intrinsic().is_some(),
      VideoPlayer::dynamic_left_out(),
      VideoPlayer::dynamic_skipped(),
    ),
    (
      "Watermark",
      Watermark::dynamic_intrinsic().is_some(),
      Watermark::dynamic_left_out(),
      Watermark::dynamic_skipped(),
    ),
    (
      "Waveform",
      Waveform::dynamic_intrinsic().is_some(),
      Waveform::dynamic_left_out(),
      Waveform::dynamic_skipped(),
    ),
    (
      "WindowChrome",
      WindowChrome::dynamic_intrinsic().is_some(),
      WindowChrome::dynamic_left_out(),
      WindowChrome::dynamic_skipped(),
    ),
  ]
  .into_iter()
  .collect()
}
