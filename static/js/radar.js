/* Radar des 6 piliers Cisco pour la page de resultats.
   Lit #radar[data-scores], valide, attend Chart.js (CDN, defer) puis dessine
   un radar lisible sur fond encre sombre aux couleurs du design system.
   Degradation propre : toute sortie anticipee est silencieuse cote UI et
   journalisee en console.warn. Aucun em dash, aucun emoji. */
(function () {
  "use strict";

  // Libelles d'axes FR exacts, dans l'ordre fige des piliers (cf. SCORING.md).
  var AXIS_LABELS = [
    "Strategie",
    "Donnees",
    "Infrastructure",
    "Talents",
    "Gouvernance",
    "Culture",
  ];

  // Couleurs derivees du design system pour un fond sombre.
  var GRID = "rgba(244, 244, 239, 0.12)"; // grille discrete derivee de --text
  var ANGLE = "rgba(244, 244, 239, 0.12)"; // lignes d'axe meme registre
  var LABEL = "#F4F4EF"; // libelles clairs (--text)
  var TICK = "#A8A89F"; // graduations gris legende (--muted)
  var GOLD = "#C9A961"; // profil or (--gold), repli si --brand absent

  // Attente bornee de Chart.js charge en defer.
  var MAX_ATTEMPTS = 20;
  var INTERVAL_MS = 100;

  /* Lit la couleur de marque pilotee par le serveur via getComputedStyle,
     avec repli sur l'or si la variable est absente. */
  function readBrand() {
    var topbar = document.querySelector(".topbar");
    if (!topbar) {
      return GOLD;
    }
    var value = getComputedStyle(topbar).getPropertyValue("--brand").trim();
    return value || GOLD;
  }

  /* Valide le tableau de scores : 6 valeurs finies bornees 0 a 100. */
  function isValidScores(scores) {
    if (!Array.isArray(scores) || scores.length !== 6) {
      return false;
    }
    return scores.every(function (n) {
      return typeof n === "number" && isFinite(n) && n >= 0 && n <= 100;
    });
  }

  /* Dessine le radar une fois Chart.js disponible et les donnees validees. */
  function render(canvas, scores) {
    var brand = readBrand();

    new window.Chart(canvas, {
      type: "radar",
      data: {
        labels: AXIS_LABELS,
        datasets: [
          {
            data: scores,
            borderColor: GOLD,
            backgroundColor: "rgba(201, 169, 97, 0.18)", // or translucide
            borderWidth: 2,
            pointBackgroundColor: GOLD,
            pointBorderColor: brand,
            pointRadius: 3,
          },
        ],
      },
      options: {
        responsive: true,
        maintainAspectRatio: true,
        plugins: {
          legend: { display: false }, // un seul jeu de donnees
        },
        scales: {
          r: {
            min: 0,
            max: 100,
            ticks: {
              stepSize: 20,
              color: TICK,
              backdropColor: "transparent",
              showLabelBackdrop: false,
            },
            grid: { color: GRID },
            angleLines: { color: ANGLE },
            pointLabels: { color: LABEL, font: { size: 13 } },
          },
        },
      },
    });
  }

  /* Attend window.Chart par polling borne, puis abandonne proprement. */
  function waitForChart(canvas, scores, attempt) {
    if (window.Chart) {
      render(canvas, scores);
      return;
    }
    if (attempt >= MAX_ATTEMPTS) {
      console.warn("radar.js : Chart.js indisponible, radar non dessine.");
      return;
    }
    setTimeout(function () {
      waitForChart(canvas, scores, attempt + 1);
    }, INTERVAL_MS);
  }

  function init() {
    var canvas = document.getElementById("radar");
    if (!canvas) {
      return; // page sans radar, sortie silencieuse
    }

    var raw = canvas.getAttribute("data-scores");
    if (!raw) {
      console.warn("radar.js : data-scores manquant.");
      return;
    }

    var scores;
    try {
      scores = JSON.parse(raw);
    } catch (e) {
      console.warn("radar.js : data-scores illisible.");
      return;
    }

    if (!isValidScores(scores)) {
      console.warn("radar.js : data-scores invalide (attendu 6 valeurs 0 a 100).");
      return;
    }

    waitForChart(canvas, scores, 0);
  }

  if (document.readyState === "loading") {
    document.addEventListener("DOMContentLoaded", init);
  } else {
    init();
  }
})();
