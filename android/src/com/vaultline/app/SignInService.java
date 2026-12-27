package com.vaultline.app;

import android.app.Notification;
import android.app.NotificationManager;
import android.app.PendingIntent;
import android.app.Service;
import android.content.Context;
import android.content.Intent;
import android.os.Handler;
import android.os.IBinder;
import android.os.Looper;

/** Android pauses an app that isn't on screen. This keeps Vaultline going while the player is in the browser. */
public final class SignInService extends Service {
    private static final String CHANNEL = "signin";
    private final Handler clock = new Handler(Looper.getMainLooper());

    static void begin(Context c) {
        try {
            Intent i = new Intent(c, SignInService.class);
            // startForegroundService came after the Android version this is compiled against.
            Context.class.getMethod("startForegroundService", Intent.class).invoke(c, i);
        } catch (Exception e) {
            // Signing in still works if the browser is quick, or by pasting the address.
        }
    }

    static void end(Context c) {
        c.stopService(new Intent(c, SignInService.class));
    }

    @Override public int onStartCommand(Intent i, int flags, int id) {
        try {
            startForeground(1, note());
            clock.removeCallbacksAndMessages(null);
            clock.postDelayed(new Runnable() { @Override public void run() { stopSelf(); } }, 10 * 60 * 1000);
        } catch (Exception e) {
            stopSelf();
        }
        return START_NOT_STICKY;
    }

    private Notification note() throws Exception {
        Class<?> channel = Class.forName("android.app.NotificationChannel");
        Object ch = channel.getConstructor(String.class, CharSequence.class, int.class).newInstance(CHANNEL, "Signing in", 2);
        NotificationManager.class.getMethod("createNotificationChannel", channel).invoke(getSystemService(Context.NOTIFICATION_SERVICE), ch);
        Notification.Builder b = Notification.Builder.class.getConstructor(Context.class, String.class).newInstance(this, CHANNEL);
        Intent back = new Intent(this, MainActivity.class).addFlags(Intent.FLAG_ACTIVITY_NEW_TASK | Intent.FLAG_ACTIVITY_SINGLE_TOP);
        return b.setSmallIcon(R.drawable.note).setContentTitle("Signing in to Bungie").setContentText("Approve it in your browser, then come back.")
                .setContentIntent(PendingIntent.getActivity(this, 0, back, PendingIntent.FLAG_IMMUTABLE | PendingIntent.FLAG_UPDATE_CURRENT)).build();
    }

    @Override public void onDestroy() {
        clock.removeCallbacksAndMessages(null);
        super.onDestroy();
    }

    @Override public IBinder onBind(Intent i) {
        return null;
    }
}
