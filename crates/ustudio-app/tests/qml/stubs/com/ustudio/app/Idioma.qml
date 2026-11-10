pragma Singleton
import QtQuick 2.15

// Imitação do `Idioma` (ponte Rust) para as suítes sem o programa: o texto
// volta como está, em português.
QtObject {
    function tr(texto) { return texto; }
    function msg(texto) { return texto; }
    function atual() { return "pt-BR"; }
}
