package com.vaultline.app;

import android.content.Context;
import android.os.Handler;
import android.os.Looper;
import android.util.Base64;
import java.io.BufferedReader;
import java.io.File;
import java.io.IOException;
import java.io.InputStreamReader;
import java.io.OutputStream;
import java.nio.charset.StandardCharsets;
import java.security.SecureRandom;

/** Vaultline itself: the same program as on Windows, running beside this app and ending with it. */
final class Engine {
    interface Listener {
        void ready(String address);
        void open(String address);
        void signedIn();
        void install(File f);
        void failed(String why);
    }

    private static Engine now;
    private static Tunnel tunnel;

    private final Handler main = new Handler(Looper.getMainLooper());
    private volatile Process process;
    private volatile Listener listener;
    private volatile String address;
    private volatile String problem;

    /** The running engine, or a new one if it isn't running any more. */
    static synchronized Engine get(Context c, Listener l) {
        if (now == null || !now.alive()) {
            now = new Engine();
            now.listener = l;
            now.launch(c.getApplicationContext());
        } else {
            now.listener = l;
            if (now.address != null) l.ready(now.address);
        }
        return now;
    }

    static synchronized boolean running() {
        return now != null && now.alive();
    }

    static synchronized void drop(Listener l) {
        if (now != null && now.listener == l) now.listener = null;
    }

    private boolean alive() {
        Process p = process;
        if (problem != null || p == null) return problem == null;
        try {
            p.exitValue();
            return false;
        } catch (IllegalThreadStateException e) {
            return true;
        }
    }

    private void launch(final Context c) {
        Tunnel.start(new Runnable() { @Override public void run() { work(c); } });
    }

    private void work(Context c) {
        try {
            synchronized (Engine.class) {
                if (tunnel == null) {
                    byte[] p = new byte[24];
                    new SecureRandom().nextBytes(p);
                    String w = Vault.hex(p);
                    tunnel = new Tunnel(w, Base64.encodeToString(("v:" + w).getBytes(StandardCharsets.US_ASCII), Base64.NO_WRAP));
                    Tunnel.start(tunnel);
                }
            }
            String key = Vault.key(c);
            ProcessBuilder b = new ProcessBuilder(new File(c.getApplicationInfo().nativeLibraryDir, "libvaultline.so").getPath(), "--phone");
            b.directory(c.getFilesDir());
            b.environment().put("VAULTLINE_DATA", new File(c.getFilesDir(), "data").getPath());
            b.environment().put("VAULTLINE_PROXY", tunnel.address());
            b.environment().put("TMPDIR", c.getCacheDir().getPath());
            b.redirectErrorStream(true);
            process = b.start();
            // Kept open: when this app goes, the pipe closes and the engine ends too.
            OutputStream o = process.getOutputStream();
            o.write((key + "\n").getBytes(StandardCharsets.US_ASCII));
            o.flush();
            BufferedReader r = new BufferedReader(new InputStreamReader(process.getInputStream(), StandardCharsets.UTF_8));
            String l, last = "";
            while ((l = r.readLine()) != null) {
                last = l;
                heard(l);
            }
            int code = process.waitFor();
            if (address == null) fail("Vaultline couldn't start on this phone (" + code + "). " + last);
        } catch (Exception e) {
            fail("Vaultline couldn't start on this phone. " + e.getMessage());
        }
    }

    private void heard(final String l) {
        if (l.startsWith("READY ")) address = l.substring(6);
        if (l.startsWith("FAILED ")) {
            fail(l.substring(7));
            return;
        }
        main.post(new Runnable() { @Override public void run() {
            Listener x = listener;
            if (x == null) return;
            if (l.startsWith("READY ")) x.ready(address);
            else if (l.startsWith("OPEN https://")) x.open(l.substring(5));
            else if (l.equals("SIGNIN done")) x.signedIn();
            else if (l.startsWith("INSTALL /")) x.install(new File(l.substring(8)));
        } });
    }

    private void fail(final String why) {
        problem = why;
        main.post(new Runnable() { @Override public void run() {
            Listener x = listener;
            if (x != null) x.failed(why);
        } });
    }
}
