package com.vaultline.app;

import android.app.Activity;
import android.content.ActivityNotFoundException;
import android.content.Intent;
import android.net.Uri;
import android.os.Bundle;
import android.view.Gravity;
import android.view.View;
import android.view.ViewGroup;
import android.webkit.RenderProcessGoneDetail;
import android.webkit.ValueCallback;
import android.webkit.WebSettings;
import android.webkit.WebView;
import android.webkit.WebViewClient;
import android.widget.Button;
import android.widget.FrameLayout;
import android.widget.LinearLayout;
import android.widget.ProgressBar;
import android.widget.TextView;
import android.widget.Toast;
import java.io.File;

/** One screen that shows Vaultline's own page. */
public final class MainActivity extends Activity implements Engine.Listener {
    private FrameLayout root;
    private WebView web;
    private String address;

    @Override protected void onCreate(Bundle b) {
        super.onCreate(b);
        root = new FrameLayout(this);
        root.setBackgroundColor(0xff33343f);
        setContentView(root);
        begin();
    }

    private void begin() {
        address = null;
        root.removeAllViews();
        ProgressBar p = new ProgressBar(this);
        root.addView(p, new FrameLayout.LayoutParams(ViewGroup.LayoutParams.WRAP_CONTENT, ViewGroup.LayoutParams.WRAP_CONTENT, Gravity.CENTER));
        Engine.get(this, this);
    }

    @Override public void ready(String a) {
        if (isDestroyed() || a.equals(address)) return;
        address = a;
        closeWeb();
        web = new WebView(this);
        web.setBackgroundColor(0xff33343f);
        web.setOverScrollMode(View.OVER_SCROLL_NEVER);
        WebSettings s = web.getSettings();
        s.setJavaScriptEnabled(true);
        s.setDomStorageEnabled(true);
        s.setAllowFileAccess(false);
        s.setAllowContentAccess(false);
        s.setTextZoom(100);
        web.setWebViewClient(new WebViewClient() {
            @Override public boolean shouldOverrideUrlLoading(WebView v, String url) {
                if (address != null && url.startsWith("http://127.0.0.1:48128/")) return false;
                if (url.startsWith("https://")) open(url);
                return true;
            }
            // Android may stop the page to save memory. Start it again instead of closing the app.
            public boolean onRenderProcessGone(WebView v, RenderProcessGoneDetail d) {
                begin();
                return true;
            }
        });
        root.removeAllViews();
        root.addView(web, new FrameLayout.LayoutParams(ViewGroup.LayoutParams.MATCH_PARENT, ViewGroup.LayoutParams.MATCH_PARENT));
        web.loadUrl(a);
    }

    @Override public void open(String url) {
        if (url.contains("/OAuth/Authorize")) SignInService.begin(this);
        try {
            startActivity(new Intent(Intent.ACTION_VIEW, Uri.parse(url)).addCategory(Intent.CATEGORY_BROWSABLE));
        } catch (ActivityNotFoundException e) {
            Toast.makeText(this, "No browser was found on this phone.", Toast.LENGTH_LONG).show();
        }
    }

    @Override public void signedIn() {
        SignInService.end(this);
        tell("PHONE.front()");
    }

    @Override public void failed(String why) {
        if (isDestroyed()) return;
        address = null;
        closeWeb();
        root.removeAllViews();
        LinearLayout l = new LinearLayout(this);
        l.setOrientation(LinearLayout.VERTICAL);
        l.setGravity(Gravity.CENTER);
        int d = (int) (24 * getResources().getDisplayMetrics().density);
        l.setPadding(d, d, d, d);
        TextView t = new TextView(this);
        t.setText(why);
        t.setTextColor(0xfff3f2ef);
        t.setTextSize(17);
        t.setTextIsSelectable(true);
        t.setPadding(0, 0, 0, d);
        Button again = new Button(this);
        again.setText("Try again");
        again.setOnClickListener(new View.OnClickListener() { @Override public void onClick(View v) { begin(); } });
        l.addView(t);
        l.addView(again);
        root.addView(l, new FrameLayout.LayoutParams(ViewGroup.LayoutParams.MATCH_PARENT, ViewGroup.LayoutParams.MATCH_PARENT));
    }

    @Override public void install(final File f) {
        // Copying the file takes a moment, so it doesn't hold up the screen.
        final MainActivity me = this;
        Tunnel.start(new Runnable() { @Override public void run() {
            final String why = InstallReceiver.start(me, f);
            if (why != null) runOnUiThread(new Runnable() { @Override public void run() { Toast.makeText(me, why, Toast.LENGTH_LONG).show(); } });
        } });
    }

    private void tell(String js) {
        if (web != null) web.evaluateJavascript("try{" + js + "}catch(e){}", null);
    }

    private void closeWeb() {
        if (web == null) return;
        root.removeView(web);
        web.destroy();
        web = null;
    }

    @Override protected void onResume() {
        super.onResume();
        // Android may have ended the engine while the app was away.
        if (address != null && !Engine.running()) begin();
        else tell("PHONE.front()");
    }

    @Override public void onBackPressed() {
        if (web == null) {
            moveTaskToBack(true);
            return;
        }
        web.evaluateJavascript("(()=>{try{return PHONE.back()}catch(e){return false}})()", new ValueCallback<String>() {
            @Override public void onReceiveValue(String v) {
                if (!"true".equals(v)) moveTaskToBack(true);
            }
        });
    }

    @Override protected void onDestroy() {
        Engine.drop(this);
        closeWeb();
        super.onDestroy();
    }
}
