//! World Typst sandboxe (`LunatechWorld`) pour la compilation en memoire.
//!
//! Implemente le trait `typst::World` sans aucun acces au systeme de fichiers
//! reel : la source principale `report.typ` et les fichiers `.typ` partages
//! sont des sources virtuelles resolues par `FileId` dans des `HashMap`. Les
//! ressources lourdes et immuables (`Library` standard, `FontBook`) sont mises
//! en cache une fois dans des `OnceLock` au niveau module. Tout chemin inconnu
//! renvoie une erreur Typst propre, jamais un panic.
//!
//! Voir plan 01-pdf-report, section "Implementation du World".

use std::collections::HashMap;
use std::sync::OnceLock;

use comemo::Prehashed;
use typst::diag::{FileError, FileResult};
use typst::foundations::{Bytes, Datetime};
use typst::syntax::{FileId, Source, VirtualPath};
use typst::text::{Font, FontBook};
use typst::Library;

use super::fonts::embedded_fonts;

/// Cache de la bibliotheque standard Typst, construite une seule fois.
static LIBRARY: OnceLock<Prehashed<Library>> = OnceLock::new();

/// Cache du `FontBook` derive des polices Inter embarquees, construit une fois.
static BOOK: OnceLock<Prehashed<FontBook>> = OnceLock::new();

/// Renvoie la bibliotheque standard Typst, mise en cache au niveau module.
fn library() -> &'static Prehashed<Library> {
    LIBRARY.get_or_init(|| Prehashed::new(Library::default()))
}

/// Renvoie le `FontBook` des polices embarquees, mis en cache au niveau module.
fn book() -> &'static Prehashed<FontBook> {
    BOOK.get_or_init(|| Prehashed::new(FontBook::from_fonts(embedded_fonts())))
}

/// World Typst en memoire, totalement sandboxe.
///
/// La source principale est le contenu de `report.typ`, exposee via un
/// `FileId` virtuel. Des sources `.typ` supplementaires (themes, sections) et
/// des fichiers binaires (SVG, polices) peuvent etre enregistres comme sources
/// virtuelles. Aucune lecture disque n'est jamais effectuee : un chemin inconnu
/// renvoie `FileError::NotFound`.
pub struct LunatechWorld {
    /// Identifiant virtuel de la source principale `report.typ`.
    main_id: FileId,
    /// Sources Typst virtuelles (`.typ`) indexees par identifiant de fichier.
    sources: HashMap<FileId, Source>,
    /// Fichiers binaires virtuels (SVG, polices) indexes par identifiant.
    files: HashMap<FileId, Bytes>,
}

impl LunatechWorld {
    /// Cree un World a partir du contenu de la source principale `report.typ`.
    ///
    /// La source principale recoit le chemin virtuel `/report.typ`. Les sources
    /// et fichiers additionnels sont enregistres ensuite via
    /// [`LunatechWorld::with_virtual_source`] et
    /// [`LunatechWorld::with_virtual_file`].
    pub fn new(main_source: String) -> Self {
        let main_id = FileId::new(None, VirtualPath::new("/report.typ"));
        let source = Source::new(main_id, main_source);
        let mut sources = HashMap::new();
        sources.insert(main_id, source);
        Self {
            main_id,
            sources,
            files: HashMap::new(),
        }
    }

    /// Enregistre une source Typst virtuelle additionnelle (theme, section).
    ///
    /// Le `path` est un chemin virtuel absolu (par exemple `/theme.typ`) que les
    /// `import`/`include` du template resolvent en memoire. Retourne `self` pour
    /// permettre le chainage.
    pub fn with_virtual_source(mut self, path: &str, content: String) -> Self {
        let id = FileId::new(None, VirtualPath::new(path));
        self.sources.insert(id, Source::new(id, content));
        self
    }

    /// Enregistre un fichier binaire virtuel (SVG, police) accessible en lecture.
    ///
    /// Le `path` est un chemin virtuel absolu. Retourne `self` pour le chainage.
    pub fn with_virtual_file(mut self, path: &str, bytes: impl Into<Bytes>) -> Self {
        let id = FileId::new(None, VirtualPath::new(path));
        self.files.insert(id, bytes.into());
        self
    }
}

impl typst::World for LunatechWorld {
    fn library(&self) -> &Prehashed<Library> {
        library()
    }

    fn book(&self) -> &Prehashed<FontBook> {
        book()
    }

    fn main(&self) -> Source {
        // La source principale est toujours presente (inseree dans new).
        // En cas d'absence anormale, on renvoie une source detachee vide
        // plutot que de paniquer.
        self.sources
            .get(&self.main_id)
            .cloned()
            .unwrap_or_else(|| Source::detached(String::new()))
    }

    fn source(&self, id: FileId) -> FileResult<Source> {
        self.sources
            .get(&id)
            .cloned()
            .ok_or_else(|| FileError::NotFound(id.vpath().as_rootless_path().to_path_buf()))
    }

    fn file(&self, id: FileId) -> FileResult<Bytes> {
        self.files
            .get(&id)
            .cloned()
            .ok_or_else(|| FileError::NotFound(id.vpath().as_rootless_path().to_path_buf()))
    }

    fn font(&self, index: usize) -> Option<Font> {
        embedded_fonts().get(index).cloned()
    }

    fn today(&self, _offset: Option<i64>) -> Option<Datetime> {
        // Date du jour en UTC derivee de chrono, rendu deterministe pour le PDF.
        use chrono::Datelike;
        let now = chrono::Utc::now().date_naive();
        Datetime::from_ymd(now.year(), now.month() as u8, now.day() as u8)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use typst::World;

    #[test]
    fn world_resout_library_book_et_main_sans_panic() {
        let world = LunatechWorld::new("= Titre".to_string());
        // library et book renvoient les caches au niveau module.
        let _ = world.library();
        // Le FontBook indexe au moins les 4 graisses Inter embarquees :
        // l'index 3 doit donc exister.
        assert!(
            world.book().info(3).is_some(),
            "au moins quatre fontes attendues dans le FontBook"
        );
        // La source principale doit refleter le contenu fourni.
        assert_eq!(world.main().text(), "= Titre");
    }

    #[test]
    fn font_renvoie_les_polices_embarquees() {
        let world = LunatechWorld::new("= Titre".to_string());
        assert!(
            world.font(0).is_some(),
            "la premiere police embarquee doit etre disponible"
        );
        // Index hors limites : None, pas de panic.
        assert!(world.font(9999).is_none());
    }

    #[test]
    fn source_inconnue_renvoie_une_erreur_pas_un_panic() {
        let world = LunatechWorld::new("= Titre".to_string());
        let inconnu = FileId::new(None, VirtualPath::new("/inexistant.typ"));
        let res = world.source(inconnu);
        assert!(
            matches!(res, Err(FileError::NotFound(_))),
            "un chemin de source inconnu doit renvoyer NotFound"
        );
    }

    #[test]
    fn fichier_inconnu_renvoie_une_erreur_pas_un_panic() {
        let world = LunatechWorld::new("= Titre".to_string());
        let inconnu = FileId::new(None, VirtualPath::new("/inexistant.svg"));
        let res = world.file(inconnu);
        assert!(
            matches!(res, Err(FileError::NotFound(_))),
            "un chemin de fichier inconnu doit renvoyer NotFound"
        );
    }

    #[test]
    fn sources_et_fichiers_virtuels_sont_resolus() {
        let world = LunatechWorld::new("= Titre".to_string())
            .with_virtual_source("/theme.typ", "#let primary = blue".to_string())
            .with_virtual_file("/logo.svg", b"<svg></svg>".to_vec());

        let theme_id = FileId::new(None, VirtualPath::new("/theme.typ"));
        assert_eq!(
            world
                .source(theme_id)
                .expect("source virtuelle resolue")
                .text(),
            "#let primary = blue"
        );

        let logo_id = FileId::new(None, VirtualPath::new("/logo.svg"));
        assert!(
            world.file(logo_id).is_ok(),
            "le fichier binaire virtuel doit etre resolu"
        );
    }

    #[test]
    fn today_renvoie_une_date_utc() {
        let world = LunatechWorld::new("= Titre".to_string());
        assert!(
            world.today(None).is_some(),
            "today doit renvoyer une date valide"
        );
    }

    // Smoke test bout en bout : la source minimale "= Titre" doit compiler sans
    // erreur fatale via typst::compile, avec les polices embarquees et la
    // bibliotheque standard. Verifie que le sandbox est suffisant pour un
    // document trivial (pas d'import ni de fichier externe).
    #[test]
    fn compile_source_minimale_sans_erreur_fatale() {
        let world = LunatechWorld::new("= Titre\n\nUn paragraphe.".to_string());
        let mut tracer = typst::eval::Tracer::new();
        let result = typst::compile(&world, &mut tracer);
        assert!(
            result.is_ok(),
            "la compilation de la source minimale doit reussir, erreurs : {:?}",
            result.err()
        );
    }

    // Garantie reelle pour T-01-09 : une source virtuelle enregistree n'est pas
    // seulement resolue par source(id), elle est referencable depuis le document
    // principal. On importe un theme virtuel et on utilise sa valeur exportee.
    // Si le World ne servait pas la source virtuelle a l'import, la compilation
    // echouerait sur "file not found", ce que le simple source(id) ne prouve pas.
    #[test]
    fn source_virtuelle_importee_compile_depuis_le_document_principal() {
        let theme = "#let titre = \"Audit Lunatech\"".to_string();
        let main = "#import \"/theme.typ\": titre\n= #titre".to_string();
        let world = LunatechWorld::new(main).with_virtual_source("/theme.typ", theme);

        let mut tracer = typst::eval::Tracer::new();
        let result = typst::compile(&world, &mut tracer);
        assert!(
            result.is_ok(),
            "l'import d'une source virtuelle doit compiler, erreurs : {:?}",
            result.err()
        );
    }

    // with_virtual_file doit servir exactement les octets enregistres, pas une
    // copie tronquee ou transformee. L'existant ne verifiait que is_ok().
    #[test]
    fn fichier_virtuel_sert_les_octets_exacts() {
        let contenu = b"<svg><rect/></svg>".to_vec();
        let world = LunatechWorld::new("= Titre".to_string())
            .with_virtual_file("/logo.svg", contenu.clone());

        let logo_id = FileId::new(None, VirtualPath::new("/logo.svg"));
        let bytes = world
            .file(logo_id)
            .expect("le fichier virtuel doit etre resolu");
        assert_eq!(
            bytes.as_ref(),
            contenu.as_slice(),
            "les octets servis doivent etre identiques a ceux enregistres"
        );

        // Un id distinct reste en erreur : pas de fuite ni de fallback silencieux.
        let autre_id = FileId::new(None, VirtualPath::new("/autre.svg"));
        assert!(
            matches!(world.file(autre_id), Err(FileError::NotFound(_))),
            "un fichier non enregistre doit rester NotFound"
        );
    }

    // Le chainage des deux builders sur un meme World ne doit pas ecraser la
    // source principale inseree par new : main() reste intacte et les ajouts
    // coexistent (source virtuelle et fichier virtuel).
    #[test]
    fn le_chainage_des_builders_preserve_la_source_principale() {
        let world = LunatechWorld::new("= Principal".to_string())
            .with_virtual_source("/section.typ", "Section".to_string())
            .with_virtual_file("/img.svg", b"<svg/>".to_vec());

        assert_eq!(
            world.main().text(),
            "= Principal",
            "la source principale ne doit pas etre ecrasee par les builders"
        );
        let section_id = FileId::new(None, VirtualPath::new("/section.typ"));
        assert!(
            world.source(section_id).is_ok(),
            "la source virtuelle ajoutee doit rester resolue"
        );
        let img_id = FileId::new(None, VirtualPath::new("/img.svg"));
        assert!(
            world.file(img_id).is_ok(),
            "le fichier virtuel ajoute doit rester resolu"
        );
    }

    // Determinisme du sandbox : deux Worlds distincts partagent les ressources
    // immuables mises en cache au niveau module (Library et FontBook). On compare
    // l'identite des references, ce qui prouve l'absence de reconstruction par
    // instance (cout de parsing paye une seule fois, AC determinisme du plan).
    #[test]
    fn deux_worlds_partagent_library_et_book_en_cache() {
        let a = LunatechWorld::new("= A".to_string());
        let b = LunatechWorld::new("= B".to_string());

        assert!(
            std::ptr::eq(a.library(), b.library()),
            "la Library doit etre partagee entre instances via le cache module"
        );
        assert!(
            std::ptr::eq(a.book(), b.book()),
            "le FontBook doit etre partage entre instances via le cache module"
        );
    }

    // Le rendu d'un meme document doit etre reproductible : deux compilations du
    // meme World produisent le meme nombre de frames et les memes dimensions de
    // page. Garde-fou contre une source de non-determinisme dans le sandbox
    // (hors today, volontairement non fige ici).
    #[test]
    fn la_compilation_dun_meme_document_est_reproductible() {
        let source = "= Titre\n\nContenu stable.".to_string();
        let world = LunatechWorld::new(source);

        let mut tracer1 = typst::eval::Tracer::new();
        let doc1 = typst::compile(&world, &mut tracer1).expect("premiere compilation");
        let mut tracer2 = typst::eval::Tracer::new();
        let doc2 = typst::compile(&world, &mut tracer2).expect("seconde compilation");

        assert_eq!(
            doc1.pages.len(),
            doc2.pages.len(),
            "deux rendus du meme document doivent avoir le meme nombre de pages"
        );
        let taille1: Vec<_> = doc1.pages.iter().map(|p| p.frame.size()).collect();
        let taille2: Vec<_> = doc2.pages.iter().map(|p| p.frame.size()).collect();
        assert_eq!(
            taille1, taille2,
            "les dimensions de page doivent etre identiques d'un rendu a l'autre"
        );
    }

    // today doit renvoyer une date coherente sans la figer en dur (fragile). On
    // verifie un encadrement plausible de l'annee : le World vit a partir de
    // 2026, et la date UTC ne saurait depasser largement le futur proche.
    #[test]
    fn today_renvoie_une_annee_plausible() {
        let world = LunatechWorld::new("= Titre".to_string());
        let date = world
            .today(None)
            .expect("today doit renvoyer une date valide");
        let annee = date.year().expect("la date doit porter une annee");
        assert!(
            (2026..=2100).contains(&annee),
            "annee attendue dans une plage plausible, obtenu {annee}"
        );
    }
}
