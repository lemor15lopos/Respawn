package app.respawn.chat;

import android.content.BroadcastReceiver;
import android.content.Context;
import android.content.Intent;
import android.content.pm.PackageInstaller;
import android.widget.Toast;

public class Instalado extends BroadcastReceiver {
    @Override
    @SuppressWarnings("deprecation")
    public void onReceive(Context c, Intent i) {
        int e = i.getIntExtra(PackageInstaller.EXTRA_STATUS, PackageInstaller.STATUS_FAILURE);
        if (e == PackageInstaller.STATUS_PENDING_USER_ACTION) {
            Intent p = i.getParcelableExtra(Intent.EXTRA_INTENT);
            if (p != null) c.startActivity(p.addFlags(Intent.FLAG_ACTIVITY_NEW_TASK));
        } else if (e != PackageInstaller.STATUS_SUCCESS && e != PackageInstaller.STATUS_FAILURE_ABORTED) {
            Toast.makeText(c, "No se pudo instalar la actualización", Toast.LENGTH_LONG).show();
        }
    }
}
