package app.respawn.chat;

import android.content.BroadcastReceiver;
import android.content.Context;
import android.content.Intent;

public class Encendido extends BroadcastReceiver {
    @Override
    public void onReceive(Context c, Intent i) {
        Puente.preparar(c);
        Servicio.ajustar(c);
    }
}
