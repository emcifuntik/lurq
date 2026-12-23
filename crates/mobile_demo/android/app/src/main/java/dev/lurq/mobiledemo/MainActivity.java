package dev.lurq.mobiledemo;

import com.google.androidgamesdk.GameActivity;

/** The window. Everything else is in the library, from its {@code android_main} on. */
public class MainActivity extends GameActivity {
  static {
    System.loadLibrary("mobile_demo");
  }
}
