package app.respawn.chat;

import android.app.Notification;
import android.app.NotificationChannel;
import android.app.NotificationManager;
import android.app.PendingIntent;
import android.content.ContentValues;
import android.content.Context;
import android.content.Intent;
import android.content.SharedPreferences;
import android.media.AudioAttributes;
import android.media.RingtoneManager;
import android.net.Uri;
import android.provider.MediaStore;
import java.io.FileInputStream;
import java.io.InputStream;
import java.io.OutputStream;

public final class Puente {
    static {
        System.loadLibrary("respawn_movil");
    }

    static volatile Context app;
    static volatile Actividad actividad;
    static volatile boolean llamada;

    static native void empezar(Context app, String carpeta);

    static native void recibir(String orden, String dato);

    static synchronized void preparar(Context c) {
        if (app != null) return;
        app = c.getApplicationContext();
        NotificationManager n = app.getSystemService(NotificationManager.class);
        n.createNotificationChannel(new NotificationChannel("fondo", "Conexión en segundo plano", NotificationManager.IMPORTANCE_MIN));
        n.createNotificationChannel(new NotificationChannel("mensajes", "Mensajes", NotificationManager.IMPORTANCE_HIGH));
        NotificationChannel l = new NotificationChannel("llamadas", "Llamadas", NotificationManager.IMPORTANCE_HIGH);
        l.setSound(RingtoneManager.getDefaultUri(RingtoneManager.TYPE_RINGTONE), new AudioAttributes.Builder().setUsage(AudioAttributes.USAGE_NOTIFICATION_RINGTONE).build());
        l.enableVibration(true);
        n.createNotificationChannel(l);
        empezar(app, app.getFilesDir().getPath());
    }

    static SharedPreferences ajustes(Context c) {
        return c.getSharedPreferences("ajustes", Context.MODE_PRIVATE);
    }

    static PendingIntent abrir(String canal) {
        Intent i = new Intent(app, Actividad.class).setAction("canal:" + canal).addFlags(Intent.FLAG_ACTIVITY_NEW_TASK);
        if (!canal.isEmpty()) i.putExtra("canal", canal);
        return PendingIntent.getActivity(app, 0, i, PendingIntent.FLAG_IMMUTABLE | PendingIntent.FLAG_UPDATE_CURRENT);
    }

    static Notification fija(Context c) {
        return new Notification.Builder(c, "fondo").setSmallIcon(R.drawable.aviso).setContentTitle("Respawn").setContentText(llamada ? "En llamada" : "Recibiendo mensajes").setOngoing(true).setContentIntent(abrir("")).build();
    }

    static String pedir(String orden, String a, String b, String c) {
        try {
            return hacer(orden, a, b, c);
        } catch (Exception e) {
            return "";
        }
    }

    private static String hacer(String orden, String a, String b, String c) throws Exception {
        NotificationManager n = app.getSystemService(NotificationManager.class);
        Actividad v = actividad;
        switch (orden) {
            case "avisar":
            case "llama": {
                boolean suena = orden.equals("llama");
                Notification x = new Notification.Builder(app, suena ? "llamadas" : "mensajes").setSmallIcon(R.drawable.aviso).setColor(0xff7c5cff).setContentTitle(a).setContentText(b)
                    .setStyle(new Notification.BigTextStyle().bigText(b)).setAutoCancel(true).setCategory(suena ? Notification.CATEGORY_CALL : Notification.CATEGORY_MESSAGE).setContentIntent(abrir(c)).build();
                if (suena) x.flags |= Notification.FLAG_INSISTENT;
                n.notify(c, suena ? 3 : 2, x);
                return "1";
            }
            case "quitar":
                n.cancel(a, b.equals("llama") ? 3 : 2);
                return "1";
            case "dentro":
                if (ajustes(app).getBoolean("dentro", false) == a.equals("1")) return "1";
                ajustes(app).edit().putBoolean("dentro", a.equals("1")).commit();
                Servicio.ajustar(app);
                return "1";
            case "fondo":
                return ajustes(app).getBoolean("fondo", true) ? "1" : "";
            case "poner-fondo":
                ajustes(app).edit().putBoolean("fondo", a.equals("1")).commit();
                Servicio.ajustar(app);
                if (v != null && a.equals("1")) v.runOnUiThread(v::sinAhorro);
                return "1";
            case "llamada":
                llamada = a.equals("1");
                Servicio.ajustar(app);
                return "1";
            case "micro":
                if (app.checkSelfPermission("android.permission.RECORD_AUDIO") == 0) return "1";
                if (v != null) v.runOnUiThread(() -> v.requestPermissions(new String[] {"android.permission.RECORD_AUDIO"}, 2));
                return "";
            case "al-fondo":
                if (v != null) v.runOnUiThread(() -> v.moveTaskToBack(true));
                return "1";
            case "elegir": {
                if (v == null) return "";
                Intent i = new Intent(Intent.ACTION_OPEN_DOCUMENT).addCategory(Intent.CATEGORY_OPENABLE).setType(a).putExtra(Intent.EXTRA_ALLOW_MULTIPLE, b.equals("1"));
                v.runOnUiThread(() -> {
                    try {
                        v.startActivityForResult(i, Actividad.ELEGIR);
                    } catch (Exception e) {
                        recibir("elegidos", "");
                    }
                });
                return "1";
            }
            case "guardar": {
                ContentValues d = new ContentValues();
                d.put(MediaStore.MediaColumns.DISPLAY_NAME, b);
                d.put(MediaStore.MediaColumns.MIME_TYPE, c);
                d.put(MediaStore.MediaColumns.IS_PENDING, 1);
                Uri u = app.getContentResolver().insert(MediaStore.Downloads.EXTERNAL_CONTENT_URI, d);
                try (InputStream e = new FileInputStream(a); OutputStream o = app.getContentResolver().openOutputStream(u)) {
                    byte[] m = new byte[65536];
                    int k;
                    while ((k = e.read(m)) > 0) o.write(m, 0, k);
                } catch (Exception e) {
                    app.getContentResolver().delete(u, null, null);
                    return "";
                }
                d.clear();
                d.put(MediaStore.MediaColumns.IS_PENDING, 0);
                app.getContentResolver().update(u, d, null, null);
                return "1";
            }
        }
        return "";
    }
}
