package app.respawn.chat;

import android.app.NativeActivity;
import android.content.Intent;
import android.net.Uri;
import android.os.Bundle;
import android.os.PowerManager;
import android.provider.OpenableColumns;
import android.provider.Settings;
import java.io.File;
import java.io.FileOutputStream;
import java.io.InputStream;
import java.io.OutputStream;
import java.util.ArrayList;
import java.util.List;

public class Actividad extends NativeActivity {
    static final int ELEGIR = 7;
    static final long TOPE = 50L * 1024 * 1024;

    @Override
    protected void onCreate(Bundle b) {
        Puente.preparar(this);
        Puente.recibir("con-ventana", "");
        Puente.actividad = this;
        super.onCreate(b);
        Servicio.ajustar(this);
        if (b == null) entrar(getIntent());
        List<String> p = new ArrayList<>();
        p.add("android.permission.RECORD_AUDIO");
        if (android.os.Build.VERSION.SDK_INT >= 33) p.add("android.permission.POST_NOTIFICATIONS");
        if (!Puente.ajustes(this).getBoolean("pedido", false)) {
            Puente.ajustes(this).edit().putBoolean("pedido", true).apply();
            requestPermissions(p.toArray(new String[0]), 1);
        }
    }

    @Override
    public void onRequestPermissionsResult(int n, String[] p, int[] r) {
        super.onRequestPermissionsResult(n, p, r);
        if (n == 1 && Servicio.quiere(this)) sinAhorro();
    }

    void sinAhorro() {
        try {
            if (!getSystemService(PowerManager.class).isIgnoringBatteryOptimizations(getPackageName()))
                startActivity(new Intent(Settings.ACTION_REQUEST_IGNORE_BATTERY_OPTIMIZATIONS, Uri.parse("package:" + getPackageName())));
        } catch (Exception e) {
        }
    }

    void entrar(Intent i) {
        if (i == null) return;
        String canal = i.getStringExtra("canal");
        if (canal != null) Puente.recibir("canal", canal);
        else if (Intent.ACTION_VIEW.equals(i.getAction()) && i.getData() != null && "respawn".equals(i.getData().getScheme()))
            Puente.recibir("enlace", i.getData().toString());
    }

    @Override
    protected void onNewIntent(Intent i) {
        super.onNewIntent(i);
        setIntent(i);
        entrar(i);
    }

    @Override
    protected void onResume() {
        super.onResume();
        Puente.recibir("visible", "1");
    }

    @Override
    protected void onPause() {
        Puente.recibir("visible", "0");
        super.onPause();
    }

    @Override
    protected void onDestroy() {
        super.onDestroy();
        if (Puente.actividad != this) return;
        Puente.actividad = null;
        Puente.recibir("elegidos", "");
        Puente.llamada = false;
        Servicio.ajustar(this);
        if (Servicio.quiere(this)) Puente.recibir("sin-ventana", "");
    }

    @Override
    public void finish() {
        Puente.recibir("atras", "");
    }

    @Override
    protected void onActivityResult(int n, int r, Intent i) {
        super.onActivityResult(n, r, i);
        if (n != ELEGIR) return;
        List<Uri> l = new ArrayList<>();
        if (r == RESULT_OK && i != null) {
            if (i.getClipData() != null) for (int k = 0; k < Math.min(10, i.getClipData().getItemCount()); k++) l.add(i.getClipData().getItemAt(k).getUri());
            else if (i.getData() != null) l.add(i.getData());
        }
        new Thread(() -> {
            StringBuilder s = new StringBuilder();
            File base = new File(getCacheDir(), "elegidos/" + System.currentTimeMillis());
            for (int k = 0; k < l.size(); k++) {
                try {
                    File c = new File(base, "" + k);
                    c.mkdirs();
                    File f = new File(c, nombre(l.get(k)));
                    try (InputStream e = getContentResolver().openInputStream(l.get(k)); OutputStream o = new FileOutputStream(f)) {
                        byte[] b = new byte[65536];
                        long t = 0;
                        int m;
                        while (t <= TOPE && (m = e.read(b)) > 0) {
                            o.write(b, 0, m);
                            t += m;
                        }
                    }
                    s.append(f.getPath()).append('\n');
                } catch (Exception e) {
                }
            }
            Puente.recibir("elegidos", s.toString());
        }).start();
    }

    String nombre(Uri u) {
        String n = null;
        try (android.database.Cursor c = getContentResolver().query(u, new String[] {OpenableColumns.DISPLAY_NAME}, null, null, null)) {
            if (c != null && c.moveToFirst()) n = c.getString(0);
        } catch (Exception e) {
        }
        n = n == null ? "archivo" : n.replaceAll("[/\\\\\\p{Cntrl}]", "_");
        if (n.length() > 120) n = n.substring(n.length() - 120);
        return n.isEmpty() || n.equals(".") || n.equals("..") ? "archivo" : n;
    }
}
