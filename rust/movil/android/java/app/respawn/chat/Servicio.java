package app.respawn.chat;

import android.app.Notification;
import android.app.Service;
import android.content.Context;
import android.content.Intent;
import android.content.pm.PackageManager;
import android.content.pm.ServiceInfo;
import android.os.Build;
import android.os.IBinder;
import android.os.PowerManager;

public class Servicio extends Service {
    private PowerManager.WakeLock despierto;

    static boolean quiere(Context c) {
        return Puente.ajustes(c).getBoolean("fondo", true) && Puente.ajustes(c).getBoolean("dentro", false);
    }

    static void ajustar(Context c) {
        try {
            Intent i = new Intent(c, Servicio.class);
            if (quiere(c) || Puente.llamada) c.startForegroundService(i);
            else c.stopService(i);
        } catch (Exception e) {
        }
    }

    @Override
    public void onCreate() {
        super.onCreate();
        Puente.preparar(this);
        despierto = getSystemService(PowerManager.class).newWakeLock(PowerManager.PARTIAL_WAKE_LOCK, "respawn:avisos");
        despierto.acquire();
    }

    @Override
    public int onStartCommand(Intent i, int f, int n) {
        Notification a = Puente.fija(this);
        int normal = Build.VERSION.SDK_INT >= 34 ? ServiceInfo.FOREGROUND_SERVICE_TYPE_SPECIAL_USE : 0;
        boolean micro = Puente.llamada && Build.VERSION.SDK_INT >= 30 && checkSelfPermission("android.permission.RECORD_AUDIO") == PackageManager.PERMISSION_GRANTED;
        try {
            poner(a, micro ? normal | ServiceInfo.FOREGROUND_SERVICE_TYPE_MICROPHONE : normal);
        } catch (Exception e) {
            try {
                poner(a, normal);
            } catch (Exception e2) {
                stopSelf();
                return START_NOT_STICKY;
            }
        }
        if (Puente.actividad == null) {
            if (!quiere(this)) {
                stopSelf();
                return START_NOT_STICKY;
            }
            Puente.recibir("sin-ventana", "");
        }
        return START_STICKY;
    }

    private void poner(Notification a, int tipo) {
        if (tipo == 0) startForeground(1, a);
        else startForeground(1, a, tipo);
    }

    @Override
    public void onDestroy() {
        if (despierto.isHeld()) despierto.release();
        super.onDestroy();
    }

    @Override
    public IBinder onBind(Intent i) {
        return null;
    }
}
