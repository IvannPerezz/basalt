import type { Messages } from './en'

export const es: Messages = {
  app: { version: 'Versión {version}' },
  error: {
    io: 'No se ha podido leer o escribir un archivo.',
    invalid_input: 'Algunos datos introducidos no son válidos.',
    invalid_data: 'Un archivo está dañado o tiene un formato inesperado.',
    unsafe_path: 'Se ha bloqueado un archivo porque su ruta no es segura.',
    not_found: 'No se ha encontrado.',
    network: 'No se ha podido conectar. Comprueba tu conexión a internet.',
    hash_mismatch: 'Un archivo descargado ha llegado dañado.',
    disk_full: 'No hay suficiente espacio en el disco.',
    java_unavailable: 'No se ha encontrado una versión de Java compatible.',
    cancelled: 'Se ha cancelado la operación.',
    internal: 'Algo ha fallado. Inténtalo de nuevo.',
  },
}
