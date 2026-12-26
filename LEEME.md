# Respawn: puesta en marcha

## 1. Servidor (plan gratuito de Supabase)
1. Cree una cuenta y un proyecto en https://supabase.com
2. En **SQL Editor**, pegue todo `base_de_datos.sql` y pulse **Run**.
3. Copie la **Project URL** y la clave **publishable / anon** en `config.js`.
   Nunca ponga ahí la clave `secret` ni `service_role`.
4. Para probar rápido: en Authentication, desactive **Confirm email**.

## 2. Web
Suba esta carpeta a Netlify (app.netlify.com/drop), Cloudflare Pages o GitHub Pages.

## 3. Móvil
Abra su web en el móvil:
- Android (Chrome): menú ⋮ > Instalar aplicación
- iPhone (Safari): Compartir > Añadir a pantalla de inicio

## 4. Windows
Opción rápida: abra la web en Edge o Chrome > Instalar aplicación.
Opción .exe (necesita Node.js):

    cd escritorio
    npm install
    npm run exe

El .exe aparece en `escritorio/dist`.

## Temas
Un `.tema` es un archivo de texto (mire la carpeta `temas`). Se instala desde 🎨.
Campos: nombre, fondo, fondo2, panel, texto, suave, acento, acento2 (colores #rrggbb),
radio (0-24), fuente (sistema, mono, serif, redonda), compacto (true/false).

## Límites
El plan gratuito tiene topes de espacio y tráfico, y pausa los proyectos sin actividad.
