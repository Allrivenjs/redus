# Política de privacidad de redus

Última actualización: 23 de diciembre de 2026

redus es un programa de escritorio de código abierto que avisa de las
reuniones de tus calendarios de Google. Se ejecuta por completo en tu equipo.

## Qué datos usa

Con tu autorización, redus lee tu calendario principal de Google con el
permiso de solo lectura `calendar.readonly`: título, horario, ubicación y
enlaces de los eventos, y el correo de la cuenta conectada. No puede crear,
modificar ni borrar eventos.

## Para qué los usa

Solo para mostrarte avisos, la próxima reunión en la barra y la agenda del
día, y para abrir el enlace de la reunión que elijas.

## Dónde se guardan

Solo en tu equipo, en archivos que únicamente tu usuario puede leer:

- el permiso de acceso, en `~/.config/redus/tokens/`;
- una copia de los próximos eventos, en `~/.cache/redus/`.

redus no tiene servidores. Se comunica directamente con Google y no envía,
vende ni comparte tus datos con nadie, no los usa para publicidad ni para
entrenar modelos de IA, y no recopila estadísticas de uso.

El uso de la información recibida de las API de Google cumple la
[Política de Datos del Usuario de los Servicios de las API de Google](https://developers.google.com/terms/api-services-user-data-policy),
incluidos los requisitos de uso limitado.

## Cómo borrarlos

- `redus auth remove <correo>` borra el permiso guardado de una cuenta.
- Puedes revocar el acceso en <https://myaccount.google.com/permissions>.
- Borrar `~/.config/redus` y `~/.cache/redus` elimina todo lo guardado.

## Contacto

<https://github.com/Allrivenjs/redus/issues>
