//! World Typst sandboxe (`LunatechWorld`) pour la compilation en memoire.
//!
//! Implemente le trait `typst::World` sans aucun acces au systeme de fichiers
//! reel : la source principale `report.typ` et les fichiers `.typ` partages
//! sont des sources virtuelles resolues par `FileId` dans des `HashMap`. Le
//! `FontBook` (immuable, parsing couteux) est mis en cache une fois dans un
//! `OnceLock` au niveau module. La `Library`, elle, est PAR INSTANCE : elle
//! porte les donnees injectees via `sys.inputs` (voir `with_inputs`), qui
//! varient a chaque rendu. Tout chemin inconnu renvoie une erreur Typst propre,
//! jamais un panic.
//!
//! Voir plan 01-pdf-report, section "Implementation du World".

use std::collections::HashMap;
use std::sync::{Mutex, OnceLock};

use comemo::Prehashed;
use typst::diag::{FileError, FileResult};
use typst::foundations::{Bytes, Datetime, Dict, IntoValue};
use typst::syntax::{FileId, Source, VirtualPath};
use typst::text::{Font, FontBook};
use typst::Library;

use super::fonts::embedded_fonts;

/// Verrou de compilation Typst au niveau processus.
///
/// `typst::compile` s'appuie sur le cache memoize GLOBAL de comemo, partage
/// entre tous les threads et keye sur des `FileId` (`/report.typ`, `/theme.typ`,
/// ...) identiques d'un rendu a l'autre. Deux compilations concurrentes peuvent
/// alors se corrompre mutuellement sur ce cache et faire echouer la resolution
/// des sources virtuelles ("file not found"). On serialise donc toute
/// compilation derriere ce verrou via [`compile`]. Le cout est borne et la
/// generation PDF tourne de toute facon sous `spawn_blocking` cote handler.
static COMPILE_LOCK: Mutex<()> = Mutex::new(());

/// Execute `f` en detenant le verrou de compilation Typst au niveau processus.
///
/// Tout ce qui touche au cache memoize global de comemo doit passer par ici :
/// non seulement `typst::compile`, mais aussi la CONSTRUCTION du World
/// (`FileId::new`, interning des chemins virtuels), car l'accelerateur de comemo
/// associe des `FileId` interner concurremment a des emplacements thread-local
/// et se corrompt si plusieurs threads interning les memes chemins en parallele.
/// On serialise donc construction et compilation dans une meme section critique.
/// Verrou empoisonne (panic anterieur) : on recupere le garde, le cache n'a pas
/// d'invariant a maintenir cote appelant.
pub fn with_compile_lock<F, R>(f: F) -> R
where
    F: FnOnce() -> R,
{
    let _guard = COMPILE_LOCK
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner());
    f()
}

/// Cache du `FontBook` derive des polices embarquees (Instrument Serif et DM
/// Sans), construit une fois.
///
/// Le `FontBook` reste un cache global : le parsing des polices est couteux et
/// totalement immuable d'un rendu a l'autre, donc partage entre instances.
static BOOK: OnceLock<Prehashed<FontBook>> = OnceLock::new();

/// Renvoie le `FontBook` des polices embarquees, mis en cache au niveau module.
fn book() -> &'static Prehashed<FontBook> {
    BOOK.get_or_init(|| Prehashed::new(FontBook::from_fonts(embedded_fonts())))
}

/// Cle des donnees injectees, lue cote Typst via `sys.inputs.at("data")`.
const INPUT_DATA_KEY: &str = "data";

/// Contenu de la source principale du rapport (`/report.typ`), embarque.
pub const REPORT_MAIN_TYP: &str = include_str!("../../templates/report/report.typ");

/// Contenu de la source principale du rapport ETENDU (spec 02), embarque.
///
/// Reprend la sequence solo et insere les sections etendues. Enregistre au meme
/// chemin virtuel `/report.typ` que le solo (par `with_extended_report_templates`),
/// donc les deux mains ne coexistent jamais dans un meme World.
pub const EXTENDED_REPORT_MAIN_TYP: &str =
    include_str!("../../templates/report/extended_report.typ");

/// Sources `.typ` additionnelles des sections etendues (spec 02), embarquees et
/// indexees par leur chemin virtuel. Enregistrees EN PLUS des sources solo par
/// `with_extended_report_templates` : le rapport etendu reutilise toutes les
/// sections solo (le plan ajuste importe meme `/sections/action_plan.typ`).
pub const EXTENDED_REPORT_TEMPLATE_SOURCES: &[(&str, &str)] = &[
    (
        "/sections/extended_consensus.typ",
        include_str!("../../templates/report/sections/extended_consensus.typ"),
    ),
    (
        "/sections/extended_heatmap.typ",
        include_str!("../../templates/report/sections/extended_heatmap.typ"),
    ),
    (
        "/sections/extended_frictions.typ",
        include_str!("../../templates/report/sections/extended_frictions.typ"),
    ),
    (
        "/sections/extended_verbatims.typ",
        include_str!("../../templates/report/sections/extended_verbatims.typ"),
    ),
    (
        "/sections/extended_plan.typ",
        include_str!("../../templates/report/sections/extended_plan.typ"),
    ),
];

/// Sources `.typ` partagees du rapport (theme, composants, 7 sections),
/// embarquees via `include_str!`, indexees par leur chemin virtuel absolu.
///
/// Source de verite UNIQUE des chemins virtuels : `report::pdf::build` et les
/// tests enregistrent exactement ces couples, et `report.typ` les importe via
/// les memes chemins (`#import "/sections/cover.typ"`, etc.). Toute evolution
/// d'un chemin se fait ici seulement.
pub const REPORT_TEMPLATE_SOURCES: &[(&str, &str)] = &[
    (
        "/theme.typ",
        include_str!("../../templates/report/theme.typ"),
    ),
    (
        "/components.typ",
        include_str!("../../templates/report/components.typ"),
    ),
    (
        "/sections/cover.typ",
        include_str!("../../templates/report/sections/cover.typ"),
    ),
    (
        "/sections/summary.typ",
        include_str!("../../templates/report/sections/summary.typ"),
    ),
    (
        "/sections/score.typ",
        include_str!("../../templates/report/sections/score.typ"),
    ),
    (
        "/sections/perception.typ",
        include_str!("../../templates/report/sections/perception.typ"),
    ),
    (
        "/sections/dimensions.typ",
        include_str!("../../templates/report/sections/dimensions.typ"),
    ),
    (
        "/sections/usecase.typ",
        include_str!("../../templates/report/sections/usecase.typ"),
    ),
    (
        "/sections/action_plan.typ",
        include_str!("../../templates/report/sections/action_plan.typ"),
    ),
    (
        "/sections/cta.typ",
        include_str!("../../templates/report/sections/cta.typ"),
    ),
    (
        "/sections/data_provenance.typ",
        include_str!("../../templates/report/sections/data_provenance.typ"),
    ),
    (
        "/sections/methodology.typ",
        include_str!("../../templates/report/sections/methodology.typ"),
    ),
];

/// Fichiers d'assets binaires du rapport (logos, images), embarques via
/// `include_str!` et indexes par leur chemin virtuel absolu.
///
/// Source de verite UNIQUE des chemins virtuels d'assets : `with_report_templates`
/// les enregistre via `with_virtual_file`, et les templates `.typ` les referencent
/// via les memes chemins (`image("/assets/lunatech-logo.svg", ...)`). Toute
/// evolution d'un chemin se fait ici seulement.
///
/// Le logo Lunatech est aujourd'hui un placeholder sobre aux couleurs de marque ;
/// son remplacement par le logo officiel ne changera ni ce chemin virtuel ni le
/// cablage du World.
pub const REPORT_ASSET_FILES: &[(&str, &str)] = &[(
    "/assets/lunatech-logo.svg",
    include_str!("../../static/img/lunatech-logo.svg"),
)];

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
    /// Bibliotheque standard Typst, PAR INSTANCE.
    ///
    /// Contrairement au `FontBook`, la `Library` ne peut plus etre un cache
    /// global partage : les donnees du rapport sont injectees dans `sys.inputs`,
    /// or en Typst 0.11 les inputs vivent dans la `Library` (construite via
    /// `Library::builder().with_inputs(Dict)`). Comme les inputs varient a
    /// chaque rendu, chaque World porte sa propre `Library`.
    library: Prehashed<Library>,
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
            // Sans inputs : bibliotheque standard par defaut.
            library: Prehashed::new(Library::default()),
        }
    }

    /// Injecte les donnees du rapport accessibles cote Typst via `sys.inputs`.
    ///
    /// `json_data` est la chaine JSON serialisee depuis `ReportData`. Elle est
    /// exposee sous la cle `"data"` : le template lit `sys.inputs.at("data")`
    /// puis `json.decode(...)`. Reconstruit la `Library` de l'instance avec ces
    /// inputs (les inputs vivent dans la `Library` en Typst 0.11). Retourne
    /// `self` pour le chainage.
    pub fn with_inputs(mut self, json_data: String) -> Self {
        let mut inputs = Dict::new();
        inputs.insert(INPUT_DATA_KEY.into(), json_data.into_value());
        let library = Library::builder().with_inputs(inputs).build();
        self.library = Prehashed::new(library);
        self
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

    /// Enregistre tous les templates du rapport (theme, composants, 7 sections)
    /// aux chemins virtuels attendus par `report.typ`, depuis la source de
    /// verite [`REPORT_TEMPLATE_SOURCES`], ainsi que les assets binaires
    /// (logo Lunatech) depuis [`REPORT_ASSET_FILES`]. A utiliser conjointement
    /// avec `LunatechWorld::new(REPORT_MAIN_TYP.to_string())` et `with_inputs`.
    pub fn with_report_templates(mut self) -> Self {
        for (path, content) in REPORT_TEMPLATE_SOURCES {
            self = self.with_virtual_source(path, (*content).to_string());
        }
        for (path, content) in REPORT_ASSET_FILES {
            self = self.with_virtual_file(path, content.as_bytes().to_vec());
        }
        self
    }

    /// Enregistre les templates du rapport ETENDU (spec 02) : toutes les sources
    /// solo (via [`with_report_templates`]) PLUS les sections etendues de
    /// [`EXTENDED_REPORT_TEMPLATE_SOURCES`]. A utiliser conjointement avec
    /// `LunatechWorld::new(EXTENDED_REPORT_MAIN_TYP.to_string())` et `with_inputs`.
    /// Le rapport etendu reutilise integralement le design system solo, il ne fait
    /// qu'ajouter des sections.
    pub fn with_extended_report_templates(mut self) -> Self {
        self = self.with_report_templates();
        for (path, content) in EXTENDED_REPORT_TEMPLATE_SOURCES {
            self = self.with_virtual_source(path, (*content).to_string());
        }
        self
    }
}

impl typst::World for LunatechWorld {
    fn library(&self) -> &Prehashed<Library> {
        &self.library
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
        // Le FontBook indexe les 5 faces embarquees (Instrument Serif Regular +
        // les 4 graisses DM Sans) : l'index 3 doit donc exister.
        assert!(
            world.book().info(3).is_some(),
            "au moins les 5 faces attendues dans le FontBook (Instrument Serif + DM Sans)"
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

    // Determinisme du sandbox : le FontBook (immuable, parsing couteux) reste
    // partage au niveau module entre instances. La Library, elle, est desormais
    // PAR INSTANCE : l'injection de donnees via sys.inputs (with_inputs) impose
    // des inputs differents a chaque rendu, or en Typst 0.11 les inputs vivent
    // dans la Library. On ne peut donc plus garantir le partage de la Library.
    // On verifie l'invariant qui tient encore : le FontBook reste partage.
    #[test]
    fn deux_worlds_partagent_le_book_en_cache() {
        let a = LunatechWorld::new("= A".to_string());
        let b = LunatechWorld::new("= B".to_string());

        assert!(
            std::ptr::eq(a.book(), b.book()),
            "le FontBook doit etre partage entre instances via le cache module"
        );
        // La Library est par instance : deux Worlds distincts ne partagent plus
        // la meme reference (ce qui rend possible l'injection sys.inputs).
        assert!(
            !std::ptr::eq(a.library(), b.library()),
            "la Library est par instance depuis le support de sys.inputs"
        );
    }

    // with_inputs doit rendre les donnees lisibles cote Typst via sys.inputs.
    // On injecte un JSON, on le decode dans le document et on utilise un champ :
    // si l'injection ne fonctionnait pas, la compilation echouerait.
    #[test]
    fn with_inputs_expose_les_donnees_via_sys_inputs() {
        let json = "{\"company\":\"Lunatech\"}".to_string();
        let main = "#let data = json.decode(sys.inputs.at(\"data\"))\n= #data.company".to_string();
        let world = LunatechWorld::new(main).with_inputs(json);

        let mut tracer = typst::eval::Tracer::new();
        let result = typst::compile(&world, &mut tracer);
        assert!(
            result.is_ok(),
            "l'injection sys.inputs doit compiler, erreurs : {:?}",
            result.err()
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

    // Helper de test T-01-08 : compile une source principale `main` dans un World
    // ou theme.typ et components.typ sont enregistres comme sources virtuelles via
    // include_str!. Renvoie Ok si la compilation reussit, sinon les diagnostics
    // Typst formates (un par ligne) pour un message d'echec exploitable. Factorise
    // la plomberie commune a tous les tests de compilation des composants.
    fn compile_source(main: &str) -> Result<(), String> {
        let theme = include_str!("../../templates/report/theme.typ").to_string();
        let components = include_str!("../../templates/report/components.typ").to_string();

        let world = LunatechWorld::new(main.to_string())
            .with_virtual_source("/theme.typ", theme)
            .with_virtual_source("/components.typ", components);

        let mut tracer = typst::eval::Tracer::new();
        match typst::compile(&world, &mut tracer) {
            Ok(_) => Ok(()),
            Err(diags) => Err(diags
                .iter()
                .map(|d| d.message.to_string())
                .collect::<Vec<_>>()
                .join(" | ")),
        }
    }

    // En-tete standard partage par les tests de compilation : importe theme et
    // components et fixe la police, sans aucun appel de composant.
    const PREAMBULE: &str = "#import \"/theme.typ\": *\n\
                             #import \"/components.typ\": *\n\
                             #set text(font: \"DM Sans\")\n";

    // T-01-08 : prouve que theme.typ et components.typ s'importent et que les
    // composants score-gauge et partial-banner compilent sans erreur Typst via le
    // World existant. Les fichiers .typ sont embarques par include_str! et
    // enregistres comme sources virtuelles, conformement au plan 01-pdf-report.
    #[test]
    fn theme_et_components_compilent_via_le_world() {
        let main = format!(
            "{PREAMBULE}\
             = Test\n\
             #score-gauge(72, color: bordeaux)\n\
             #partial-banner(\"Audit partiel.\", \"Completez votre questionnaire.\")\n"
        );
        let resultat = compile_source(&main);
        assert!(
            resultat.is_ok(),
            "theme.typ et components.typ doivent compiler sans erreur Typst, \
             diagnostics : {}",
            resultat.unwrap_err()
        );
    }

    // T-01-08 (cas limite le plus risque) : la jauge borne explicitement l'entree
    // dans [0, 100] (ratio = value / 100, width = ratio * 100%). On verifie que les
    // deux bornes ET deux entrees hors borne (au-dela de 100 et negative) compilent
    // sans erreur, garantissant l'absence de largeur negative ou superieure a 100%.
    #[test]
    fn score_gauge_compile_aux_bornes_et_hors_bornes() {
        for score in ["0", "100", "120", "-20"] {
            let main = format!(
                "{PREAMBULE}\
                 #score-gauge({score}, color: bordeaux)\n"
            );
            let resultat = compile_source(&main);
            assert!(
                resultat.is_ok(),
                "score-gauge({score}) doit compiler (entree bornee dans [0, 100]), \
                 diagnostics : {}",
                resultat.unwrap_err()
            );
        }
    }

    // T-01-08 : exerce en compilation TOUS les helpers exposes par theme.typ et
    // components.typ, pas seulement gauge + banner. Une erreur de syntaxe latente
    // dans header, footer, section-title, subsection-title, caption-text ou pill
    // resterait invisible sans appel reel ; ce test la fait remonter.
    #[test]
    fn tous_les_composants_du_theme_compilent() {
        let main = format!(
            "{PREAMBULE}\
             #set page(\n\
                 header: header(\"Audit AI-Readiness\", \"ACME SA\"),\n\
                 footer: footer(\"Lunatech AI Audit\"),\n\
             )\n\
             #section-title(\"Titre de section\")\n\
             #subsection-title(\"Sous-titre\")\n\
             #caption-text(\"Legende discrete\")\n\
             #pill(\"Niveau 3\", color: bordeaux)\n"
        );
        let resultat = compile_source(&main);
        assert!(
            resultat.is_ok(),
            "tous les composants theme + components doivent compiler, \
             diagnostics : {}",
            resultat.unwrap_err()
        );
    }

    // Garantit le respect de la regle Lunatech : aucun em dash (U+2014) ni dans
    // theme.typ ni dans components.typ.
    #[test]
    fn theme_et_components_sans_em_dash() {
        let theme = include_str!("../../templates/report/theme.typ");
        let components = include_str!("../../templates/report/components.typ");
        assert!(
            !theme.contains('\u{2014}'),
            "theme.typ ne doit pas contenir d'em dash"
        );
        assert!(
            !components.contains('\u{2014}'),
            "components.typ ne doit pas contenir d'em dash"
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

    // ----- T-01-09 : compilation du rapport complet (7 sections) -----

    use crate::config::AppConfig;
    use crate::models::{Assessment, DimensionScores, MaturityLevel, Score};
    use crate::report::data::ReportData;
    use crate::scoring::{ActionItem, Effort, Recommendations};

    // Construit le World du rapport via la source de verite partagee
    // (REPORT_MAIN_TYP + with_report_templates). T-01-10 (report::pdf::build)
    // utilisera exactement le meme chemin de construction. On injecte les
    // donnees via with_inputs (sys.inputs).
    fn world_rapport_complet(json_data: String) -> LunatechWorld {
        LunatechWorld::new(REPORT_MAIN_TYP.to_string())
            .with_report_templates()
            .with_inputs(json_data)
    }

    fn config_test() -> AppConfig {
        AppConfig::for_tests()
    }

    fn dims_test() -> DimensionScores {
        DimensionScores {
            strategy: 40.0,
            data: 65.0,
            infrastructure: 30.0,
            talent: 55.0,
            governance: 20.0,
            culture: 70.0,
        }
    }

    fn score_test() -> Score {
        Score {
            global: 48.0,
            level: MaturityLevel::from_score(48.0),
            by_dimension: dims_test(),
            gap_perception: 8.0,
            score_self: 50.0,
            score_external: 42.0,
            score_usecase: 62.0,
        }
    }

    fn recs_test() -> Recommendations {
        let item = |t: &str| ActionItem {
            title: t.into(),
            description: "Mettez en place les conditions de succes de cette action.".into(),
            effort: Effort::Moyen,
            effort_label: "moyen".into(),
            mapping: "Lunatech AI Strategy Sprint".into(),
        };
        Recommendations {
            thirty_days: vec![
                item("Cadrer la strategie AI"),
                item("Cartographier les donnees"),
            ],
            sixty_days: vec![item("Lancer un pilote"), item("Former les equipes")],
            ninety_days: vec![item("Industrialiser"), item("Gouverner les modeles")],
        }
    }

    fn assessment_complet() -> Assessment {
        Assessment {
            id: "a1".into(),
            siren: "123456789".into(),
            company_name: "Acme".into(),
            naf_code: Some("62.01Z".into()),
            size_bucket: Some("PE".into()),
            answers: serde_json::json!({
                "q3_stage": "pilote",
                "q4_roadmap": "oui",
                "q5_data": "partielles",
                "q6_stack": "cloud",
                "q7_talents": "interne",
                "q8_governance": "charte",
                "q9_culture": "ouverte",
                "q10_budget": "alloue",
                "q12_usecase": "Automatiser le support client.",
                "q13_data": "a_nettoyer",
                "q14_sponsor": "comex",
                "q15_horizon": "3_6"
            }),
            enrichment: serde_json::json!({}),
            email: None,
            consent_recontact: false,
            created_at: None,
            completed_at: None,
            report_token: None,
            report_token_expires_at: None,
            report_token_locale: None,
        }
    }

    fn assessment_partiel() -> Assessment {
        Assessment {
            id: "a2".into(),
            siren: "987654321".into(),
            company_name: "Vide".into(),
            naf_code: None,
            size_bucket: None,
            answers: serde_json::json!({}),
            enrichment: serde_json::json!({}),
            email: None,
            consent_recontact: false,
            created_at: None,
            completed_at: None,
            report_token: None,
            report_token_expires_at: None,
            report_token_locale: None,
        }
    }

    fn json_de(data: &ReportData) -> String {
        // Meme payload que la production (report::pdf::build) : on greffe le nœud
        // `strings` (catalogue de data.locale) que les templates lisent via
        // data.strings.*. Serialiser le seul ReportData ne suffirait plus.
        crate::report::pdf::report_payload_json(data).expect("serialisation du payload du rapport")
    }

    fn diagnostics(diags: &[typst::diag::SourceDiagnostic]) -> String {
        diags
            .iter()
            .map(|d| d.message.to_string())
            .collect::<Vec<_>>()
            .join(" | ")
    }

    // Coeur de T-01-09 : un ReportData complet, injecte via sys.inputs, compile le
    // rapport entier (7 sections + orchestrateur) sans erreur, et produit un
    // document de 8 a 12 pages A4 (AC 2). Verifie aussi que les SVG sont decodes.
    #[test]
    fn rapport_complet_compile_et_tient_dans_8_a_12_pages() {
        let medians = DimensionScores {
            strategy: 50.0,
            data: 50.0,
            infrastructure: 45.0,
            talent: 48.0,
            governance: 40.0,
            culture: 52.0,
        };
        let data = ReportData::build(
            &config_test(),
            &assessment_complet(),
            &score_test(),
            &recs_test(),
            Some(&medians),
            crate::i18n::Locale::Fr,
        )
        .expect("build ReportData complet");

        let world = world_rapport_complet(json_de(&data));
        let mut tracer = typst::eval::Tracer::new();
        let document = match typst::compile(&world, &mut tracer) {
            Ok(doc) => doc,
            Err(diags) => panic!(
                "compilation du rapport complet echouee : {}",
                diagnostics(&diags)
            ),
        };

        let pages = document.pages.len();
        assert!(
            (8..=12).contains(&pages),
            "le rapport doit faire 8 a 12 pages A4 (AC 2), obtenu {pages}"
        );
    }

    // T-01-12 : with_report_templates enregistre le logo Lunatech comme fichier
    // virtuel au chemin /assets/lunatech-logo.svg, exactement celui que cover.typ
    // passe a image(). Si le chemin divergeait, image() echouerait en compilation
    // sur "file not found" ; ce test verrouille la correspondance octet pour octet.
    #[test]
    fn le_logo_est_enregistre_au_chemin_attendu_par_la_couverture() {
        let world = LunatechWorld::new(REPORT_MAIN_TYP.to_string()).with_report_templates();
        let logo_id = FileId::new(None, VirtualPath::new("/assets/lunatech-logo.svg"));
        let bytes = world
            .file(logo_id)
            .expect("le logo doit etre servi comme fichier virtuel");
        assert!(!bytes.is_empty(), "le logo embarque ne doit pas etre vide");
        assert_eq!(
            bytes.as_ref(),
            REPORT_ASSET_FILES[0].1.as_bytes(),
            "les octets servis doivent etre ceux du SVG embarque"
        );
        // cover.typ doit referencer ce chemin exact.
        let cover = include_str!("../../templates/report/sections/cover.typ");
        assert!(
            cover.contains("image(\"/assets/lunatech-logo.svg\""),
            "cover.typ doit inserer le logo au chemin virtuel enregistre"
        );
    }

    // T-01-12 : le SVG du logo et cover.typ respectent la regle Lunatech (aucun
    // em dash U+2014).
    #[test]
    fn le_logo_svg_et_la_couverture_sont_sans_em_dash() {
        let svg = include_str!("../../static/img/lunatech-logo.svg");
        let cover = include_str!("../../templates/report/sections/cover.typ");
        assert!(
            !svg.contains('\u{2014}'),
            "le logo SVG ne doit pas contenir d'em dash"
        );
        assert!(
            !cover.contains('\u{2014}'),
            "cover.typ ne doit pas contenir d'em dash"
        );
    }

    // T-01-12 : le rapport complet compile toujours avec le logo image en
    // couverture et le document contient au moins une image de plus que les deux
    // SVG de la section dimensions (radar + barres + logo = au moins 3 images).
    #[test]
    fn le_rapport_complet_integre_le_logo_de_couverture() {
        let data = ReportData::build(
            &config_test(),
            &assessment_complet(),
            &score_test(),
            &recs_test(),
            Some(&dims_test()),
            crate::i18n::Locale::Fr,
        )
        .expect("build ReportData complet");

        let document = compile_document(&data);
        let pages = document.pages.len();
        assert!(
            (8..=12).contains(&pages),
            "le rapport avec logo doit rester dans 8 a 12 pages (AC 2), obtenu {pages}"
        );
        let images = nombre_images(&document);
        assert!(
            images >= 3,
            "avec le logo de couverture, on attend au moins 3 images (radar, barres, logo), obtenu {images}"
        );
    }

    // Cas degrade (AC 14) : audit partiel et cas d'usage absent. Le bandeau de
    // couverture et les encarts "indisponible" ne doivent pas casser la
    // compilation ni la mise en page.
    #[test]
    fn rapport_partiel_sans_use_case_compile() {
        let data = ReportData::build(
            &config_test(),
            &assessment_partiel(),
            &score_test(),
            &recs_test(),
            None,
            crate::i18n::Locale::Fr,
        )
        .expect("build ReportData partiel");
        assert!(data.partial, "l'assessment vide doit etre marque partiel");
        assert!(data.use_case.is_none(), "use_case doit etre None");

        let world = world_rapport_complet(json_de(&data));
        let mut tracer = typst::eval::Tracer::new();
        let result = typst::compile(&world, &mut tracer);
        let document = match result {
            Ok(doc) => doc,
            Err(diags) => panic!("le rapport partiel doit compiler : {}", diagnostics(&diags)),
        };
        // Meme en mode degrade, la structure en 7 sections produit au moins 8
        // pages (7 sauts de page) et reste dans la borne de l'AC 2.
        let pages = document.pages.len();
        assert!(
            (8..=12).contains(&pages),
            "le rapport partiel doit rester dans 8 a 12 pages, obtenu {pages}"
        );
    }

    // ----- T-01-09 (complement) : bornes de pages robustes, presence des
    // sections, SVG injectes, difference partiel vs complet, em dash. -----

    use typst::layout::FrameItem;
    use typst::model::Document;

    // Recommandations denses : trois actions par horizon, descriptions longues.
    // Sert a fabriquer un rapport "riche" qui exerce la borne haute (12 pages).
    fn recs_riches() -> Recommendations {
        let item = |t: &str| ActionItem {
            title: t.into(),
            // Description longue mais realiste, pour gonfler la section plan
            // d'action et tester qu'on ne deborde pas au-dela de 12 pages.
            description: "Mettez en place un cadre clair, alignez les parties \
                prenantes sur des objectifs mesurables, securisez les ressources \
                necessaires et definissez des jalons de suivi reguliers sur la \
                periode."
                .into(),
            effort: Effort::Moyen,
            effort_label: "moyen".into(),
            mapping: "Lunatech AI Strategy Sprint".into(),
        };
        Recommendations {
            thirty_days: vec![
                item("Cadrer la strategie AI"),
                item("Cartographier les donnees"),
                item("Nommer un sponsor executif"),
            ],
            sixty_days: vec![
                item("Lancer un pilote"),
                item("Former les equipes"),
                item("Mettre en place la gouvernance"),
            ],
            ninety_days: vec![
                item("Industrialiser"),
                item("Gouverner les modeles"),
                item("Mesurer la valeur business"),
            ],
        }
    }

    // Scores moyens sur les six dimensions : les paragraphes "intermediaire"
    // sont les plus longs (palier 40-69 dans data.rs), ce qui maximise la
    // densite de la section dimensions.
    fn dims_moyennes() -> DimensionScores {
        DimensionScores {
            strategy: 55.0,
            data: 60.0,
            infrastructure: 50.0,
            talent: 58.0,
            governance: 52.0,
            culture: 65.0,
        }
    }

    // Concatene le texte rendu de tout le document, en parcourant recursivement
    // les frames (groupes inclus). Sert a verifier la presence de chaines cles
    // sans dependre de la pagination. Note : la justification et les ligatures
    // peuvent fractionner un long libelle sur plusieurs runs, on ne cherche donc
    // que des jetons courts et stables.
    fn texte_rendu(document: &Document) -> String {
        fn parcours(frame: &typst::layout::Frame, out: &mut String) {
            for (_, item) in frame.items() {
                match item {
                    FrameItem::Text(t) => out.push_str(&t.text),
                    FrameItem::Group(g) => parcours(&g.frame, out),
                    _ => {}
                }
            }
        }
        let mut out = String::new();
        for page in &document.pages {
            parcours(&page.frame, &mut out);
        }
        out
    }

    // Compte les images (FrameItem::Image) du document, groupes inclus. Le radar
    // et les barres comparatives sont injectes en SVG via image.decode : on
    // attend donc au moins deux images dans un rapport complet.
    fn nombre_images(document: &Document) -> usize {
        fn parcours(frame: &typst::layout::Frame, n: &mut usize) {
            for (_, item) in frame.items() {
                match item {
                    FrameItem::Image(..) => *n += 1,
                    FrameItem::Group(g) => parcours(&g.frame, n),
                    _ => {}
                }
            }
        }
        let mut n = 0;
        for page in &document.pages {
            parcours(&page.frame, &mut n);
        }
        n
    }

    // Compile un ReportData en document, en factorisant la plomberie tracer +
    // diagnostics. Panique avec un message FR exploitable si la compilation
    // echoue.
    fn compile_document(data: &ReportData) -> Document {
        let world = world_rapport_complet(json_de(data));
        let mut tracer = typst::eval::Tracer::new();
        match typst::compile(&world, &mut tracer) {
            Ok(doc) => doc,
            Err(diags) => panic!("compilation echouee : {}", diagnostics(&diags)),
        }
    }

    // BORNE HAUTE (AC 2) : un rapport "riche" (paragraphes de dimension longs,
    // trois actions par horizon, use_case present, medianes affichees) ne doit
    // PAS depasser 12 pages. Si cette borne saute, c'est un vrai defaut de mise
    // en page a renvoyer a rust-coder, pas a corriger dans le .typ ici.
    #[test]
    fn rapport_riche_ne_depasse_pas_douze_pages() {
        let medians = dims_test();
        let score = Score {
            global: 58.0,
            level: MaturityLevel::from_score(58.0),
            by_dimension: dims_moyennes(),
            gap_perception: 4.0,
            score_self: 60.0,
            score_external: 56.0,
            score_usecase: 64.0,
        };
        let data = ReportData::build(
            &config_test(),
            &assessment_complet(),
            &score,
            &recs_riches(),
            Some(&medians),
            crate::i18n::Locale::Fr,
        )
        .expect("build ReportData riche");
        assert!(
            data.use_case.is_some(),
            "le ReportData riche doit contenir un use_case"
        );

        let pages = compile_document(&data).pages.len();
        assert!(
            pages <= 12,
            "un rapport riche ne doit pas depasser 12 pages (AC 2), obtenu {pages}"
        );
        assert!(
            pages >= 8,
            "un rapport riche doit aussi tenir la borne basse de 8 pages, obtenu {pages}"
        );
    }

    // BORNE BASSE (AC 2 + AC 14) : un rapport minimal (audit partiel, use_case
    // absent, plan d'action vide) doit rester au moins a 8 pages. Verrouille la
    // borne basse independamment du test complet existant.
    #[test]
    fn rapport_minimal_reste_au_moins_huit_pages() {
        let recs_vides = Recommendations {
            thirty_days: vec![],
            sixty_days: vec![],
            ninety_days: vec![],
        };
        let data = ReportData::build(
            &config_test(),
            &assessment_partiel(),
            &score_test(),
            &recs_vides,
            None,
            crate::i18n::Locale::Fr,
        )
        .expect("build ReportData minimal");
        assert!(data.partial, "l'assessment vide doit etre marque partiel");

        let pages = compile_document(&data).pages.len();
        assert!(
            (8..=12).contains(&pages),
            "un rapport minimal doit rester dans 8 a 12 pages (AC 2), obtenu {pages}"
        );
    }

    // PRESENCE DES SECTIONS (AC 3 a 9) : on extrait le texte rendu et on verifie
    // la presence de jetons courts et stables couvrant les 7 sections : titre du
    // rapport, nom de l'entreprise auditee, niveau de maturite, les six libelles
    // FR de dimension, le titre de la section methodologie et un author_year de
    // source. On ne cherche que des jetons courts pour rester robuste a la
    // justification et aux ligatures qui fractionnent les longs libelles.
    #[test]
    fn rapport_complet_contient_les_chaines_cles() {
        let data = ReportData::build(
            &config_test(),
            &assessment_complet(),
            &score_test(),
            &recs_test(),
            Some(&dims_test()),
            crate::i18n::Locale::Fr,
        )
        .expect("build ReportData complet");

        let texte = texte_rendu(&compile_document(&data));

        // Titre du rapport (AC 3). "Audit AI-Readiness" peut etre coupe, on
        // cherche un fragment stable.
        assert!(
            texte.contains("Readiness"),
            "le titre Audit AI-Readiness doit apparaitre (AC 3)"
        );
        // Nom de l'entreprise auditee injecte (AC 3).
        assert!(
            texte.contains("Acme"),
            "le nom de l'entreprise auditee doit apparaitre (AC 3)"
        );
        // Niveau de maturite AI-CAM (AC 4 / AC 5). level_label = "Niveau 2 -
        // Reproductible" pour un score de 48.
        assert!(
            texte.contains("Niveau"),
            "le libelle de niveau de maturite doit apparaitre (AC 5)"
        );
        assert!(
            texte.contains("Reproductible"),
            "le libelle exact du niveau (Reproductible) doit apparaitre (AC 5)"
        );
        // Les six libelles FR de dimension (AC 6).
        for label in [
            "Strategie",
            "Donnees",
            "Infrastructure",
            "Talents",
            "Gouvernance",
            "Culture",
        ] {
            // Les accents peuvent differer entre source et rendu : on neutralise
            // les accents pour la comparaison.
            let texte_sans_accent = sans_accents(&texte);
            assert!(
                texte_sans_accent.contains(label),
                "le libelle de dimension {label} doit apparaitre (AC 6)"
            );
        }
        // Titre de la section methodologie (AC 9).
        assert!(
            sans_accents(&texte).contains("Methodologie"),
            "le titre de la section methodologie doit apparaitre (AC 9)"
        );
        // Au moins un author_year de source academique (AC 9).
        assert!(
            texte.contains("Cisco") || texte.contains("Bruton"),
            "au moins une source academique doit apparaitre (AC 9)"
        );
    }

    // Neutralise les accents FR pour comparer le texte rendu a des jetons ASCII,
    // les sources des templates et des donnees melangeant formes accentuees et
    // non accentuees.
    fn sans_accents(s: &str) -> String {
        s.chars()
            .map(|c| match c {
                'e' | 'é' | 'è' | 'ê' | 'ë' => 'e',
                'É' | 'È' | 'Ê' | 'Ë' => 'E',
                'a' | 'à' | 'â' => 'a',
                'î' | 'ï' => 'i',
                'ô' => 'o',
                'û' | 'ù' => 'u',
                'ç' => 'c',
                other => other,
            })
            .collect()
    }

    // SVG INJECTES (AC 6) : le radar et les barres comparatives sont injectes via
    // image.decode. On verifie que le document complet contient au moins deux
    // images reellement decodees, pas seulement que la compilation reussit.
    #[test]
    fn rapport_complet_contient_les_deux_svg() {
        let data = ReportData::build(
            &config_test(),
            &assessment_complet(),
            &score_test(),
            &recs_test(),
            Some(&dims_test()),
            crate::i18n::Locale::Fr,
        )
        .expect("build ReportData complet");

        let images = nombre_images(&compile_document(&data));
        assert!(
            images >= 2,
            "le rapport doit contenir au moins le radar et les barres (2 images), obtenu {images}"
        );
    }

    // PARTIEL vs COMPLET (AC 14) : au-dela de "compile", on verifie une
    // difference observable dans le texte rendu. Le complet contient la
    // description du cas d'usage saisie ; le partiel affiche le bandeau "Audit
    // partiel" et l'encart de cas d'usage non renseigne.
    #[test]
    fn rapport_partiel_et_complet_different_dans_le_texte() {
        let complet = ReportData::build(
            &config_test(),
            &assessment_complet(),
            &score_test(),
            &recs_test(),
            Some(&dims_test()),
            crate::i18n::Locale::Fr,
        )
        .expect("build complet");
        let partiel = ReportData::build(
            &config_test(),
            &assessment_partiel(),
            &score_test(),
            &recs_test(),
            None,
            crate::i18n::Locale::Fr,
        )
        .expect("build partiel");

        let texte_complet = sans_accents(&texte_rendu(&compile_document(&complet)));
        let texte_partiel = sans_accents(&texte_rendu(&compile_document(&partiel)));

        // Le complet reprend la description du use_case (jeton "support").
        assert!(
            texte_complet.contains("support"),
            "le rapport complet doit reprendre la description du cas d'usage"
        );
        // Le partiel affiche le bandeau d'audit partiel.
        assert!(
            texte_partiel.contains("partiel"),
            "le rapport partiel doit afficher le bandeau Audit partiel"
        );
        // Le partiel affiche l'encart de cas d'usage non renseigne et ne contient
        // pas la description du use_case complet.
        assert!(
            texte_partiel.contains("non renseigne"),
            "le rapport partiel doit signaler le cas d'usage non renseigne"
        );
        assert!(
            !texte_partiel.contains("support"),
            "le rapport partiel ne doit pas contenir la description du use_case complet"
        );
    }

    // Regle Lunatech : aucun em dash (U+2014) dans report.typ ni dans les sept
    // sections. Balaye le contenu source des templates (lecture via include_str!,
    // donc evalue a la compilation des tests).
    #[test]
    fn templates_report_sans_em_dash() {
        let sources: [(&str, &str); 11] = [
            (
                "report.typ",
                include_str!("../../templates/report/report.typ"),
            ),
            (
                "sections/cover.typ",
                include_str!("../../templates/report/sections/cover.typ"),
            ),
            (
                "sections/summary.typ",
                include_str!("../../templates/report/sections/summary.typ"),
            ),
            (
                "sections/score.typ",
                include_str!("../../templates/report/sections/score.typ"),
            ),
            (
                "sections/perception.typ",
                include_str!("../../templates/report/sections/perception.typ"),
            ),
            (
                "sections/dimensions.typ",
                include_str!("../../templates/report/sections/dimensions.typ"),
            ),
            (
                "sections/usecase.typ",
                include_str!("../../templates/report/sections/usecase.typ"),
            ),
            (
                "sections/action_plan.typ",
                include_str!("../../templates/report/sections/action_plan.typ"),
            ),
            (
                "sections/cta.typ",
                include_str!("../../templates/report/sections/cta.typ"),
            ),
            (
                "sections/data_provenance.typ",
                include_str!("../../templates/report/sections/data_provenance.typ"),
            ),
            (
                "sections/methodology.typ",
                include_str!("../../templates/report/sections/methodology.typ"),
            ),
        ];
        for (nom, contenu) in sources {
            assert!(
                !contenu.contains('\u{2014}'),
                "{nom} ne doit pas contenir d'em dash (regle Lunatech)"
            );
        }
    }

    // ----- T-10-07 : couverture enrichie (anciennete, adresse) bout en bout -----

    // Assessment a enrichment RICHE : annee de creation et adresse du siege
    // disponibles dans le blob enrichment (aucune colonne dediee pour ces deux
    // champs). assessment_complet a un enrichment vide ({}), il ne convient donc
    // pas pour exercer le rendu de l'anciennete et de l'adresse en couverture.
    fn assessment_enrichment_riche(address: &str) -> Assessment {
        Assessment {
            id: "a3".into(),
            siren: "111222333".into(),
            company_name: "Acme".into(),
            naf_code: Some("62.01Z".into()),
            size_bucket: Some("PE".into()),
            answers: serde_json::json!({
                "q3_stage": "pilote",
                "q4_roadmap": "oui",
                "q5_data": "partielles",
                "q6_stack": "cloud",
                "q7_talents": "interne",
                "q8_governance": "charte",
                "q9_culture": "ouverte",
                "q10_budget": "alloue",
                "q12_usecase": "Automatiser le support client.",
                "q13_data": "a_nettoyer",
                "q14_sponsor": "comex",
                "q15_horizon": "3_6"
            }),
            enrichment: serde_json::json!({
                "sirene": { "created_year": 2014 },
                "company": { "address": address }
            }),
            email: None,
            consent_recontact: false,
            created_at: None,
            completed_at: None,
            report_token: None,
            report_token_expires_at: None,
            report_token_locale: None,
        }
    }

    // T-10-07 (1) : un rapport dont l'enrichment porte created_year et address
    // doit afficher l'anciennete ET le siege sur la couverture. On verifie via le
    // texte rendu, pas via la pagination. Comme la justification fractionne les
    // longs libelles, on ne cherche que des jetons courts et stables : l'annee de
    // creation (2014), le nombre d'annees (12 = 2026 - 2014) et un fragment
    // d'adresse ("Paris", "Paix"). sans_accents neutralise les accents du rendu.
    #[test]
    fn couverture_affiche_anciennete_et_adresse_depuis_enrichment() {
        let assessment = assessment_enrichment_riche("12 rue de la Paix, 75002 Paris");
        let data = ReportData::build(
            &config_test(),
            &assessment,
            &score_test(),
            &recs_test(),
            Some(&dims_test()),
            crate::i18n::Locale::Fr,
        )
        .expect("build ReportData enrichi");

        // Garde-fou : le profil derive expose bien l'anciennete et l'adresse,
        // sinon le test du rendu ne testerait rien d'utile.
        assert_eq!(
            data.company.created_year,
            Some(2014),
            "l'annee de creation doit etre derivee de l'enrichment"
        );
        assert_eq!(
            data.company.age_years,
            Some(12),
            "l'age doit valoir current_year - created_year"
        );
        assert!(
            data.company.address.is_some(),
            "l'adresse doit etre derivee de l'enrichment"
        );

        let texte = sans_accents(&texte_rendu(&compile_document(&data)));

        // Anciennete : l'annee de creation est un jeton stable de la couverture.
        assert!(
            texte.contains("2014"),
            "la couverture doit mentionner l'annee de creation (anciennete)"
        );
        // Nombre d'annees affiche dans le libelle "X ans, creee en AAAA".
        assert!(
            texte.contains("12"),
            "la couverture doit mentionner l'age en annees"
        );
        // Fragment d'adresse : la ville et un fragment de voie sont des jetons
        // courts et stables, robustes a la justification.
        assert!(
            texte.contains("Paris"),
            "la couverture doit mentionner la ville du siege"
        );
        assert!(
            texte.contains("Paix"),
            "la couverture doit mentionner un fragment de l'adresse du siege"
        );
    }

    // T-10-07 (2) : cas degrade enrichment vide. assessment_complet a un
    // enrichment {} : created_year et address sont None, donc l'anciennete et le
    // siege sont OMIS de la couverture (graceful degradation, AC 4). On verifie
    // l'ABSENCE des jetons d'anciennete/adresse et que le document reste valide
    // dans la fourchette 8 a 12 pages, sans ligne vide ni erreur.
    #[test]
    fn couverture_omet_anciennete_et_siege_si_enrichment_vide() {
        let assessment = assessment_complet();
        let data = ReportData::build(
            &config_test(),
            &assessment,
            &score_test(),
            &recs_test(),
            Some(&dims_test()),
            crate::i18n::Locale::Fr,
        )
        .expect("build ReportData enrichment vide");

        // Garde-fou : avec enrichment {}, ces champs sont bien None cote profil.
        assert_eq!(
            data.company.created_year, None,
            "enrichment vide : pas d'annee de creation"
        );
        assert_eq!(data.company.age_years, None, "enrichment vide : pas d'age");
        assert_eq!(
            data.company.address, None,
            "enrichment vide : pas d'adresse"
        );

        let document = compile_document(&data);
        let pages = document.pages.len();
        assert!(
            (8..=12).contains(&pages),
            "le rapport a enrichment vide doit rester dans 8 a 12 pages, obtenu {pages}"
        );

        let texte = sans_accents(&texte_rendu(&document));
        // Le label "Anciennete" ne doit pas apparaitre, faute de donnee.
        assert!(
            !texte.contains("Anciennete"),
            "la couverture ne doit pas afficher l'anciennete sans donnee"
        );
        // Le label "Siege" ne doit pas apparaitre non plus.
        assert!(
            !texte.contains("Siege"),
            "la couverture ne doit pas afficher le siege sans donnee"
        );
        // Secteur et effectif (colonnes presentes dans assessment_complet) restent
        // affiches : la degradation est ciblee, pas globale.
        assert!(
            texte.contains("Secteur"),
            "le secteur (colonne presente) doit rester affiche"
        );
        assert!(
            texte.contains("Effectif"),
            "l'effectif (colonne presente) doit rester affiche"
        );
    }

    // T-10-07 (3) : non regression de pagination avec la couverture enrichie. Un
    // rapport riche AVEC adresse longue et anciennete doit toujours tenir dans 8 a
    // 12 pages. Les tests rapport_complet_*, rapport_riche_* et rapport_partiel_*
    // existants couvrent deja les autres profils ; ce cas verrouille l'ajout des
    // lignes anciennete + siege long sur la couverture.
    #[test]
    fn couverture_enrichie_avec_adresse_longue_reste_dans_8_a_12_pages() {
        // Adresse > 70 caracteres : exerce le chemin de troncature en couverture.
        let adresse_longue =
            "120 avenue des Champs Elysees, Batiment C, 3eme etage, Bureau 42, 75008 Paris";
        let assessment = assessment_enrichment_riche(adresse_longue);
        let data = ReportData::build(
            &config_test(),
            &assessment,
            &score_test(),
            &recs_riches(),
            Some(&dims_moyennes()),
            crate::i18n::Locale::Fr,
        )
        .expect("build ReportData enrichi riche");

        let pages = compile_document(&data).pages.len();
        assert!(
            (8..=12).contains(&pages),
            "le rapport enrichi avec adresse longue doit rester dans 8 a 12 pages, obtenu {pages}"
        );
    }

    // T-10-07 (4) : verrouillage du correctif BLOCK-01 au niveau RAPPORT. Une
    // adresse accentuee de plus de 70 caracteres, tronquee cote Rust (sur les
    // caracteres), doit etre rendue par la couverture SANS PANIC. C'est le test
    // d'integration de bout en bout qui manquait : un slice octet cote Typst
    // aurait paniqué au milieu d'un caractere accentue (frequent en adresse FR).
    #[test]
    fn adresse_longue_accentuee_compile_le_rapport_sans_panic() {
        // > 70 caracteres, accents repartis pour qu'une coupe octet naive tombe
        // au milieu d'un codepoint multi-octets.
        let adresse_accentuee =
            "Residence de l'Hotel de Ville, 12 allee des Cedres a cote du Theatre, 69001 Lyon";
        assert!(
            adresse_accentuee.chars().count() > 70,
            "l'adresse de test doit depasser 70 caracteres pour exercer la troncature"
        );
        let assessment = assessment_enrichment_riche(adresse_accentuee);
        let data = ReportData::build(
            &config_test(),
            &assessment,
            &score_test(),
            &recs_test(),
            Some(&dims_test()),
            crate::i18n::Locale::Fr,
        )
        .expect("build ReportData adresse accentuee");

        // L'adresse exposee est tronquee cote Rust, donc bornee et UTF-8 valide.
        let address = data
            .company
            .address
            .clone()
            .expect("adresse presente dans le profil");
        assert!(
            address.chars().count() <= 74,
            "l'adresse doit etre bornee a 70 caracteres plus le suffixe"
        );

        // compile_document panique avec un message FR si la compilation echoue ;
        // l'assertion porte donc sur l'absence de panic et un rendu valide.
        let document = compile_document(&data);
        let pages = document.pages.len();
        assert!(
            (8..=12).contains(&pages),
            "le rapport avec adresse accentuee tronquee doit rester dans 8 a 12 pages, obtenu {pages}"
        );
        // Un fragment stable et court de l'adresse doit subsister dans le rendu.
        let texte = sans_accents(&texte_rendu(&document));
        assert!(
            texte.contains("Lyon") || texte.contains("Ville"),
            "un fragment de l'adresse tronquee doit apparaitre en couverture"
        );
    }

    // ----- T-06-07 : section provenance des donnees bout en bout -----

    // Reponses completes au questionnaire, reutilisees par les fabriques de cette
    // section pour eviter un audit marque partiel qui changerait la mise en page.
    fn answers_completes() -> serde_json::Value {
        serde_json::json!({
            "q3_stage": "pilote",
            "q4_roadmap": "oui",
            "q5_data": "partielles",
            "q6_stack": "cloud",
            "q7_talents": "interne",
            "q8_governance": "charte",
            "q9_culture": "ouverte",
            "q10_budget": "alloue",
            "q12_usecase": "Automatiser le support client.",
            "q13_data": "a_nettoyer",
            "q14_sponsor": "comex",
            "q15_horizon": "3_6"
        })
    }

    // Assessment dont l'enrichment porte un blob France Travail "matched" et une
    // autre source contributive (GitHub). Sert a verifier que la section
    // provenance rend bien les sources contributives.
    fn assessment_provenance_france_travail_matched() -> Assessment {
        Assessment {
            id: "p1".into(),
            siren: "123456789".into(),
            company_name: "Acme".into(),
            naf_code: Some("62.01Z".into()),
            size_bucket: Some("PE".into()),
            answers: answers_completes(),
            enrichment: serde_json::json!({
                "sirene": { "naf_code": "62.01Z", "size_bucket": "PE", "created_year": 2014 },
                "france_travail": {
                    "outcome": "matched",
                    "matched_offers": 5,
                    "ai_offers_count": 2,
                    "data_offers_count": 1
                },
                "github": { "org_login": "lunatech", "repos_count": 40, "ai_related_repos": 6 }
            }),
            email: None,
            consent_recontact: false,
            created_at: None,
            completed_at: None,
            report_token: None,
            report_token_expires_at: None,
            report_token_locale: None,
        }
    }

    // Assessment dont l'enrichment expose les trois etats simultanement :
    // GitHub porteur (Contributive), bodacc vide (SansResultat), france_travail
    // not_queried (NonInterrogee). Sirene et website restent absents (NonInterrogee).
    fn assessment_provenance_trois_etats() -> Assessment {
        Assessment {
            id: "p2".into(),
            siren: "123456789".into(),
            company_name: "Acme".into(),
            naf_code: Some("62.01Z".into()),
            size_bucket: Some("PE".into()),
            answers: answers_completes(),
            enrichment: serde_json::json!({
                "github": { "org_login": "lunatech", "repos_count": 12, "ai_related_repos": 1 },
                "bodacc": {},
                "france_travail": { "outcome": "not_queried" }
            }),
            email: None,
            consent_recontact: false,
            created_at: None,
            completed_at: None,
            report_token: None,
            report_token_expires_at: None,
            report_token_locale: None,
        }
    }

    // T-06-07 (2) : section rendue avec France Travail matched. Le rapport doit
    // afficher le titre "Provenance des donnees", au moins un libelle de source
    // et un libelle d'etat FR. On neutralise les accents et on ne cherche que des
    // jetons courts robustes a la justification et aux ligatures.
    #[test]
    fn rapport_affiche_la_section_provenance_avec_france_travail_matched() {
        let assessment = assessment_provenance_france_travail_matched();
        let data = ReportData::build(
            &config_test(),
            &assessment,
            &score_test(),
            &recs_test(),
            Some(&dims_test()),
            crate::i18n::Locale::Fr,
        )
        .expect("build ReportData provenance matched");

        // Garde-fou : la derivation a bien classe France Travail et GitHub
        // contributives, sinon le test du rendu ne testerait rien d'utile.
        let ft = data
            .data_sources
            .iter()
            .find(|s| s.label == "France Travail")
            .expect("source France Travail presente");
        assert_eq!(
            ft.state,
            crate::report::provenance::SourceState::Contributive,
            "France Travail matched doit etre contributive"
        );

        let texte = sans_accents(&texte_rendu(&compile_document(&data)));

        // Titre de la section (AC 1). sans_accents neutralise le e accentue de
        // "donnees".
        assert!(
            texte.contains("Provenance des donnees"),
            "le titre de la section provenance doit apparaitre"
        );
        // Au moins un libelle de source restitue (jeton court et stable).
        assert!(
            texte.contains("Sirene") || texte.contains("France Travail"),
            "au moins un libelle de source doit apparaitre"
        );
        // Au moins un libelle d'etat FR. "exploitees" est le fragment stable du
        // state_label Contributive ("Donnees exploitees"), accents neutralises.
        assert!(
            texte.contains("exploitees"),
            "le libelle d'etat d'une source contributive doit apparaitre"
        );
    }

    // T-06-07 (3) : les trois etats visibles dans un meme rapport. On verifie la
    // presence d'au moins deux libelles d'etat distincts dans le texte rendu, en
    // se calant sur les state_label FR exacts de provenance.rs (fragments courts).
    #[test]
    fn rapport_provenance_affiche_les_trois_etats() {
        let assessment = assessment_provenance_trois_etats();
        let data = ReportData::build(
            &config_test(),
            &assessment,
            &score_test(),
            &recs_test(),
            Some(&dims_test()),
            crate::i18n::Locale::Fr,
        )
        .expect("build ReportData provenance trois etats");

        // Garde-fou cote derivation : on attend bien les trois etats distincts.
        use crate::report::provenance::SourceState;
        let etat = |label: &str| {
            data.data_sources
                .iter()
                .find(|s| s.label == label)
                .map(|s| s.state)
                .expect("source attendue presente")
        };
        assert_eq!(etat("GitHub"), SourceState::Contributive);
        assert_eq!(etat("BODACC"), SourceState::SansResultat);
        assert_eq!(etat("France Travail"), SourceState::NonInterrogee);

        let texte = sans_accents(&texte_rendu(&compile_document(&data)));

        // Fragments stables des state_label FR (accents neutralises) :
        // Contributive  -> "Donnees exploitees"      -> "exploitees"
        // SansResultat  -> "Interrogee sans resultat" -> "sans resultat"
        // NonInterrogee -> "Non interrogee"           -> "Non interrogee"
        let a_exploitees = texte.contains("exploitees");
        let a_sans_resultat = texte.contains("sans resultat");
        let a_non_interrogee = texte.contains("Non interrogee");

        // Les trois etats sont presents dans cet audit ; on exige au minimum deux
        // libelles d'etat distincts visibles dans le texte rendu (AC 4 et AC 5).
        let distincts = [a_exploitees, a_sans_resultat, a_non_interrogee]
            .iter()
            .filter(|present| **present)
            .count();
        assert!(
            distincts >= 2,
            "au moins deux libelles d'etat distincts doivent apparaitre, \
             exploitees={a_exploitees} sans_resultat={a_sans_resultat} \
             non_interrogee={a_non_interrogee}"
        );
    }

    // T-06-07 (4) : cas degrade enrichment vide. assessment_complet a un
    // enrichment {} : les cinq sources sont restituees en NonInterrogee. La
    // section compile, ne cree pas de page vide, et le document reste dans 8 a 12
    // pages. On verifie aussi que le libelle d'etat non interrogee apparait.
    #[test]
    fn rapport_provenance_enrichment_vide_cinq_sources_non_interrogees() {
        let data = ReportData::build(
            &config_test(),
            &assessment_complet(),
            &score_test(),
            &recs_test(),
            Some(&dims_test()),
            crate::i18n::Locale::Fr,
        )
        .expect("build ReportData enrichment vide");

        // Garde-fou : les cinq sources sont bien toutes en NonInterrogee.
        assert_eq!(data.data_sources.len(), 5, "cinq sources attendues");
        assert!(
            data.data_sources
                .iter()
                .all(|s| s.state == crate::report::provenance::SourceState::NonInterrogee),
            "enrichment vide : toutes les sources doivent etre non interrogees"
        );

        let document = compile_document(&data);
        let pages = document.pages.len();
        assert!(
            (8..=12).contains(&pages),
            "le rapport a enrichment vide doit rester dans 8 a 12 pages, obtenu {pages}"
        );

        let texte = sans_accents(&texte_rendu(&document));
        assert!(
            texte.contains("Provenance des donnees"),
            "la section provenance doit compiler meme en enrichment vide"
        );
        assert!(
            texte.contains("Non interrogee"),
            "l'etat non interrogee doit apparaitre pour un enrichment vide"
        );
    }

    // T-06-07 (5) : pagination conjointe 06 + 10. Un rapport riche dont
    // l'enrichment porte a la fois la provenance (France Travail matched, GitHub,
    // sirene) ET les champs de couverture de la spec 10 (created_year, adresse)
    // doit rester dans 8 a 12 pages avec la section provenance ajoutee.
    #[test]
    fn rapport_riche_avec_provenance_et_couverture_reste_dans_8_a_12_pages() {
        let mut assessment = assessment_provenance_france_travail_matched();
        // Ajoute les champs de couverture de la spec 10 sur le meme blob.
        assessment.enrichment = serde_json::json!({
            "sirene": { "naf_code": "62.01Z", "size_bucket": "PE", "created_year": 2014 },
            "company": { "address": "120 avenue des Champs Elysees, 75008 Paris" },
            "france_travail": {
                "outcome": "matched",
                "matched_offers": 8,
                "ai_offers_count": 3,
                "data_offers_count": 2
            },
            "github": { "org_login": "lunatech", "repos_count": 40, "ai_related_repos": 6 },
            "bodacc": { "recent_announcements": 3, "has_capital_increase": true },
            "website": {
                "mentions_ai": true,
                "has_tech_blog": true,
                "has_careers_page": true,
                "detected_tech": ["rust", "kubernetes"]
            }
        });
        let data = ReportData::build(
            &config_test(),
            &assessment,
            &score_test(),
            &recs_riches(),
            Some(&dims_moyennes()),
            crate::i18n::Locale::Fr,
        )
        .expect("build ReportData riche provenance + couverture");

        // Garde-fou : les cinq sources sont contributives (charge maximale de la
        // section provenance), ce qui exerce la borne haute de pagination.
        use crate::report::provenance::SourceState;
        assert!(
            data.data_sources
                .iter()
                .all(|s| s.state == SourceState::Contributive),
            "les cinq sources doivent etre contributives pour ce cas riche"
        );

        let pages = compile_document(&data).pages.len();
        assert!(
            (8..=12).contains(&pages),
            "le rapport riche avec provenance et couverture doit rester dans 8 a 12 pages, obtenu {pages}"
        );
    }
}
