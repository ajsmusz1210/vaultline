package com.vaultline.app;

import android.app.PendingIntent;
import android.content.BroadcastReceiver;
import android.content.Context;
import android.content.Intent;
import android.content.pm.PackageInstaller;
import android.widget.Toast;
import java.io.File;
import java.io.FileInputStream;
import java.io.InputStream;
import java.io.OutputStream;

/**
 * Hands a new version to Android's own installer, which asks the player when it has to. Android refuses it unless it's signed with the
 * same key as this one.
 */
public final class InstallReceiver extends BroadcastReceiver {
    /** Returns what went wrong, or null. */
    static String start(Context c, File f) {
        PackageInstaller in = c.getPackageManager().getPackageInstaller();
        int id = -1;
        try {
            for (PackageInstaller.SessionInfo old : in.getMySessions()) in.abandonSession(old.getSessionId());
            PackageInstaller.SessionParams p = new PackageInstaller.SessionParams(PackageInstaller.SessionParams.MODE_FULL_INSTALL);
            p.setAppPackageName(c.getPackageName());
            p.setSize(f.length());
            // Android 12 and newer can let an app update itself without asking again. Where it won't, it asks as before.
            if (android.os.Build.VERSION.SDK_INT >= 31) try {
                PackageInstaller.SessionParams.class.getMethod("setRequireUserAction", int.class).invoke(p, 2);
            } catch (ReflectiveOperationException e) { /* It asks. */ }
            id = in.createSession(p);
            PackageInstaller.Session s = in.openSession(id);
            try {
                InputStream i = new FileInputStream(f);
                OutputStream o = s.openWrite("vaultline", 0, f.length());
                try {
                    byte[] b = new byte[65536];
                    int n;
                    while ((n = i.read(b)) > 0) o.write(b, 0, n);
                    s.fsync(o);
                } finally {
                    o.close();
                    i.close();
                }
                // 1 << 25 is FLAG_MUTABLE: the installer writes its answer into this.
                PendingIntent back = PendingIntent.getBroadcast(c, id, new Intent(c, InstallReceiver.class), PendingIntent.FLAG_UPDATE_CURRENT | 1 << 25);
                s.commit(back.getIntentSender());
            } finally {
                s.close();
            }
            return null;
        } catch (Exception e) {
            if (id >= 0) try { in.abandonSession(id); } catch (RuntimeException x) { /* Already gone. */ }
            return "The update couldn't start. " + e.getMessage();
        }
    }

    @Override public void onReceive(Context c, Intent i) {
        int s = i.getIntExtra(PackageInstaller.EXTRA_STATUS, PackageInstaller.STATUS_FAILURE);
        if (s == PackageInstaller.STATUS_PENDING_USER_ACTION) {
            Intent ask = i.getParcelableExtra(Intent.EXTRA_INTENT);
            if (ask != null) c.startActivity(ask.addFlags(Intent.FLAG_ACTIVITY_NEW_TASK));
        } else if (s == PackageInstaller.STATUS_SUCCESS) {
            Toast.makeText(c, "Vaultline is updated. Open it again.", Toast.LENGTH_LONG).show();
        } else if (  s != PackageInstaller.STATUS_FAILURE_ABORTED) {
            Toast.makeText(c, "Android didn't install the update. " + i.getStringExtra(PackageInstaller.EXTRA_STATUS_MESSAGE), Toast.LENGTH_LONG).show();
        }
    }
}
