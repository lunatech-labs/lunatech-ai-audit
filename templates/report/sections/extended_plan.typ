// sections/extended_plan.typ
// Section plan d'action ajuste de l'audit etendu (spec 02) : meme plan 30-60-90
// que le solo, mais repondere vers les dimensions de friction (actions des zones
// divergentes remontees en tete de chaque horizon, cote Rust). Reutilise le rendu
// d'action du plan solo. Libelles lus dans data.strings, jetons du theme ivoire
// et bordeaux. Sans em dash ni emoji.

#import "/theme.typ": *
#import "/components.typ": *
#import "/sections/action_plan.typ": horizon

#let extended-plan(data, brand) = {
  let ext = data.strings.extended
  let plan = data.strings.report.plan
  section-title(ext.plan_title)

  text(size: size-body, fill: ink, ext.plan_intro)
  v(10pt)

  horizon(plan.horizon_30, data.extended.adjusted_plan.thirty_days, plan, brand)
  v(8pt)
  horizon(plan.horizon_60, data.extended.adjusted_plan.sixty_days, plan, brand)
  v(8pt)
  horizon(plan.horizon_90, data.extended.adjusted_plan.ninety_days, plan, brand)
}
