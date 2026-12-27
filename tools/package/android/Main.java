// Blitfin's page inside an Android app (docs/decisions/0080): the files `web/build.sh`
// makes, out of the package, in the system's WebView. Everything on the screen is the
// page's. What is here is what a browser would have done for it, or does differently:
//
// - the files, handed out under a name of their own, `.wasm` as what it is;
// - Android's "back", which is the page's `escape`, and a remote's middle key, its `enter`;
// - the display kept on while something plays (page.js), leaving the app when
//   somebody goes back from home, and the screen turned on its side for what plays:
//   the page asks for all three through `blitfinApp`.
package dev.jcquintas.blitfin;

import android.app.Activity;
import android.content.pm.ActivityInfo;
import android.content.pm.ApplicationInfo;
import android.content.pm.PackageManager;
import android.content.res.Configuration;
import android.graphics.Bitmap;
import android.graphics.Color;
import android.graphics.Rect;
import android.net.Uri;
import android.os.Build;
import android.os.Bundle;
import android.view.KeyEvent;
import android.view.View;
import android.view.WindowInsets;
import android.view.WindowInsetsController;
import android.view.WindowManager;
import android.view.inputmethod.InputMethodManager;
import android.webkit.JavascriptInterface;
import android.webkit.WebChromeClient;
import android.webkit.WebResourceRequest;
import android.webkit.WebResourceResponse;
import android.webkit.WebSettings;
import android.webkit.WebView;
import android.webkit.WebViewClient;
import android.widget.FrameLayout;
import java.io.ByteArrayInputStream;
import java.io.ByteArrayOutputStream;
import java.io.IOException;
import java.io.InputStream;
import java.nio.charset.StandardCharsets;
import java.util.Collections;

public final class Main extends Activity {
    // The name the files go by, which nothing is asked for over a network. This machine's
    // own, so that the page counts as safe and is given what a browser gives only to such,
    // and under plain http, as a server at home is: from a page under https a WebView
    // lets a server over http be asked but plays no video from it (seen on WebView 133).
    private static final String HOST = "localhost";
    private static final String HOME = "http://" + HOST + "/";

    private WebView page;
    private String additions = "";

    @Override
    protected void onCreate(Bundle state) {
        super.onCreate(state);
        additions = text("page.js");
        // A package made for trying can be looked into from a computer (chrome://inspect).
        if ((getApplicationInfo().flags & ApplicationInfo.FLAG_DEBUGGABLE) != 0) {
            WebView.setWebContentsDebuggingEnabled(true);
        }
        page = new WebView(this);
        page.setBackgroundColor(Color.BLACK);
        WebSettings settings = page.getSettings();
        settings.setJavaScriptEnabled(true);
        // Where the page keeps who is signed in and what was set.
        settings.setDomStorageEnabled(true);
        // What somebody picked plays without a second touch.
        settings.setMediaPlaybackRequiresUserGesture(false);
        page.addJavascriptInterface(new App(), "blitfinApp");
        page.setWebViewClient(new Files());
        page.setWebChromeClient(new WebChromeClient() {
            // A WebView draws a grey sign of its own where a video has no picture yet.
            @Override
            public Bitmap getDefaultVideoPoster() {
                return Bitmap.createBitmap(1, 1, Bitmap.Config.ARGB_8888);
            }
        });
        // The system's keyboard lies over a window that has the whole screen, and the page
        // is told nothing. So the page is given what the keyboard leaves, as a browser
        // gives it: it lays itself out again in that (docs/decisions/0081).
        FrameLayout around = new FrameLayout(this);
        around.addView(page);
        around.getViewTreeObserver().addOnGlobalLayoutListener(() -> {
            Rect seen = new Rect();
            around.getWindowVisibleDisplayFrame(seen);
            int[] at = new int[2];
            around.getLocationOnScreen(at);
            // Nothing, where the system made the window smaller itself (before Android 15).
            int covered = at[1] + around.getHeight() - seen.bottom;
            // A bar along the bottom is not a keyboard: a sixth of the screen or more is.
            int keyboard = covered >= around.getRootView().getHeight() / 6 ? covered : 0;
            if (around.getPaddingBottom() != keyboard) {
                around.setPadding(0, 0, 0, keyboard);
            }
        });
        setContentView(around);
        page.requestFocus();
        page.loadUrl(HOME + "index.html");
    }

    /** The files of the page, and nothing else shown in its place. */
    private final class Files extends WebViewClient {
        @Override
        public WebResourceResponse shouldInterceptRequest(WebView view, WebResourceRequest request) {
            Uri address = request.getUrl();
            if (!mine(address)) {
                // The server's: over the network, as asked.
                return null;
            }
            String path = address.getPath();
            if (path == null || path.equals("/")) {
                path = "/index.html";
            }
            try {
                InputStream file = getAssets().open("web" + path);
                boolean words = path.endsWith(".html") || path.endsWith(".js") || path.endsWith(".svg");
                return new WebResourceResponse(kind(path), words ? "utf-8" : null, file);
            } catch (IOException missing) {
                return new WebResourceResponse(
                        "text/plain",
                        "utf-8",
                        404,
                        "Not Found",
                        Collections.<String, String>emptyMap(),
                        new ByteArrayInputStream(new byte[0]));
            }
        }

        @Override
        public boolean shouldOverrideUrlLoading(WebView view, WebResourceRequest request) {
            return !mine(request.getUrl());
        }

        @Override
        public void onPageFinished(WebView view, String address) {
            view.evaluateJavascript(additions, null);
        }
    }

    /** Whether an address is the page's own: that name, and no port, which a server on
     *  the same device would have. */
    private static boolean mine(Uri address) {
        return HOST.equals(address.getHost()) && address.getPort() == -1;
    }

    /** A browser starts the program as it arrives only where it is called what it is. */
    private static String kind(String path) {
        if (path.endsWith(".html")) return "text/html";
        if (path.endsWith(".js")) return "text/javascript";
        if (path.endsWith(".wasm")) return "application/wasm";
        if (path.endsWith(".png")) return "image/png";
        if (path.endsWith(".svg")) return "image/svg+xml";
        return "application/octet-stream";
    }

    /** What the page calls, as `blitfinApp`. Not on the thread the screen is on. */
    private final class App {
        @JavascriptInterface
        public void awake(final boolean on) {
            runOnUiThread(() -> {
                if (on) {
                    getWindow().addFlags(WindowManager.LayoutParams.FLAG_KEEP_SCREEN_ON);
                } else {
                    getWindow().clearFlags(WindowManager.LayoutParams.FLAG_KEEP_SCREEN_ON);
                }
            });
        }

        /** Back from home: to what was on the screen before, with the page left as it is. */
        @JavascriptInterface
        public void leave() {
            runOnUiThread(() -> moveTaskToBack(true));
        }

        /**
         * Whether there is a screen to turn: not a television's, which stands as it
         * stands, nor a big one's, where Android leaves the turning to whoever holds it
         * (from Android 16 an app is not asked there).
         */
        @JavascriptInterface
        public boolean turns() {
            return !getPackageManager().hasSystemFeature(PackageManager.FEATURE_LEANBACK)
                    && getResources().getConfiguration().smallestScreenWidthDp < 600;
        }

        /**
         * The screen on its side, whichever of the two the device is held nearer to and
         * whatever its own turning is set to; or as the device has it again.
         */
        @JavascriptInterface
        public void turn(final boolean wide) {
            runOnUiThread(() -> setRequestedOrientation(wide
                    ? ActivityInfo.SCREEN_ORIENTATION_SENSOR_LANDSCAPE
                    : ActivityInfo.SCREEN_ORIENTATION_UNSPECIFIED));
        }
    }

    /**
     * A remote's middle key under the name the page has for it. On a field to type into,
     * where nothing can be touched, it brings the system's keyboard instead: the page asks
     * for that only where a finger did, and a television has none (docs/decisions/0081).
     * While the keyboard is up the key is the keyboard's, and does not come here.
     */
    @Override
    public boolean dispatchKeyEvent(KeyEvent event) {
        if (event.getKeyCode() != KeyEvent.KEYCODE_DPAD_CENTER) {
            return super.dispatchKeyEvent(event);
        }
        boolean untouched = getResources().getConfiguration().touchscreen
                == Configuration.TOUCHSCREEN_NOTOUCH;
        // The page keeps what it types into read-only until one of its fields has the keys.
        if (untouched && page.onCheckIsTextEditor()) {
            if (event.getAction() == KeyEvent.ACTION_UP) {
                getSystemService(InputMethodManager.class).showSoftInput(page, 0);
            }
            return true;
        }
        return super.dispatchKeyEvent(new KeyEvent(
                event.getDownTime(),
                event.getEventTime(),
                event.getAction(),
                KeyEvent.KEYCODE_ENTER,
                event.getRepeatCount(),
                event.getMetaState(),
                event.getDeviceId(),
                event.getScanCode(),
                event.getFlags(),
                event.getSource()));
    }

    /** Back is the page's to answer: it goes back, or says there is nowhere to (App.leave). */
    @Override
    @SuppressWarnings("deprecation")
    public void onBackPressed() {
        page.dispatchKeyEvent(new KeyEvent(KeyEvent.ACTION_DOWN, KeyEvent.KEYCODE_ESCAPE));
        page.dispatchKeyEvent(new KeyEvent(KeyEvent.ACTION_UP, KeyEvent.KEYCODE_ESCAPE));
    }

    /** The whole screen, on a phone too: the system's bars come back with a swipe. */
    @Override
    public void onWindowFocusChanged(boolean focused) {
        super.onWindowFocusChanged(focused);
        if (focused) {
            hideBars();
        }
    }

    @SuppressWarnings("deprecation")
    private void hideBars() {
        if (Build.VERSION.SDK_INT >= 30) {
            WindowInsetsController bars = getWindow().getInsetsController();
            if (bars != null) {
                bars.hide(WindowInsets.Type.systemBars());
                bars.setSystemBarsBehavior(WindowInsetsController.BEHAVIOR_SHOW_TRANSIENT_BARS_BY_SWIPE);
            }
        } else {
            getWindow().getDecorView().setSystemUiVisibility(
                    View.SYSTEM_UI_FLAG_IMMERSIVE_STICKY
                            | View.SYSTEM_UI_FLAG_FULLSCREEN
                            | View.SYSTEM_UI_FLAG_HIDE_NAVIGATION
                            | View.SYSTEM_UI_FLAG_LAYOUT_STABLE
                            | View.SYSTEM_UI_FLAG_LAYOUT_FULLSCREEN
                            | View.SYSTEM_UI_FLAG_LAYOUT_HIDE_NAVIGATION);
        }
    }

    @Override
    protected void onPause() {
        super.onPause();
        page.onPause();
    }

    @Override
    protected void onResume() {
        super.onResume();
        page.onResume();
    }

    @Override
    protected void onDestroy() {
        page.destroy();
        super.onDestroy();
    }

    /** A file of the package as text; nothing where it is not there. */
    private String text(String name) {
        try (InputStream file = getAssets().open(name)) {
            ByteArrayOutputStream read = new ByteArrayOutputStream();
            byte[] some = new byte[8192];
            for (int count = file.read(some); count != -1; count = file.read(some)) {
                read.write(some, 0, count);
            }
            return new String(read.toByteArray(), StandardCharsets.UTF_8);
        } catch (IOException missing) {
            return "";
        }
    }
}
