//! Ligne de commande `atsharp`, livrée avec l'IDE.
//!
//! Tout le code vit dans la bibliothèque `atsharp` (dépôt de l'interpréteur) ;
//! ce binaire n'existe que pour que les installateurs de l'IDE installent aussi
//! la commande `atsharp` dans le PATH.
fn main() -> std::process::ExitCode {
    atsharp::cli::run()
}
