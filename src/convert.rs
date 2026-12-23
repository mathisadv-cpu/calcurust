//! Conversions d'unités et calculs de dates.

use chrono::{Datelike, Days, Months, NaiveDate};

pub struct Unit {
    pub name: &'static str,
    /// valeur_de_base = valeur × facteur + décalage
    factor: f64,
    offset: f64,
}

const fn u(name: &'static str, factor: f64) -> Unit {
    Unit { name, factor, offset: 0.0 }
}

pub struct Category {
    pub name: &'static str,
    pub units: &'static [Unit],
    pub default: (usize, usize),
}

pub static CATEGORIES: &[Category] = &[
    Category {
        name: "Longueur",
        default: (3, 8),
        units: &[
            u("Nanomètres", 1e-9), u("Micromètres", 1e-6), u("Millimètres", 1e-3),
            u("Centimètres", 1e-2), u("Mètres", 1.0), u("Kilomètres", 1e3),
            u("Années-lumière", 9_460_730_472_580_800.0), u("Milles nautiques", 1852.0),
            u("Pouces", 0.0254), u("Pieds", 0.3048), u("Yards", 0.9144), u("Miles", 1609.344),
        ],
    },
    Category {
        name: "Masse",
        default: (3, 6),
        units: &[
            u("Carats", 2e-4), u("Milligrammes", 1e-6), u("Grammes", 1e-3),
            u("Kilogrammes", 1.0), u("Tonnes", 1e3), u("Onces", 0.028349523125),
            u("Livres", 0.45359237), u("Stones", 6.35029318), u("Tonnes courtes (US)", 907.18474),
        ],
    },
    Category {
        name: "Température",
        default: (0, 1),
        units: &[
            Unit { name: "Celsius", factor: 1.0, offset: 273.15 },
            Unit { name: "Fahrenheit", factor: 5.0 / 9.0, offset: 459.67 * 5.0 / 9.0 },
            u("Kelvin", 1.0),
        ],
    },
    Category {
        name: "Volume",
        default: (2, 7),
        units: &[
            u("Millilitres", 1e-3), u("Centilitres", 1e-2), u("Litres", 1.0), u("Mètres cubes", 1e3),
            u("Cuillères à café (US)", 0.00492892159375), u("Cuillères à soupe (US)", 0.01478676478125),
            u("Tasses (US)", 0.2365882365), u("Gallons (US)", 3.785411784),
            u("Pintes (UK)", 0.56826125), u("Gallons (UK)", 4.54609),
            u("Pouces cubes", 0.016387064), u("Pieds cubes", 28.316846592),
        ],
    },
    Category {
        name: "Surface",
        default: (2, 6),
        units: &[
            u("Millimètres carrés", 1e-6), u("Centimètres carrés", 1e-4), u("Mètres carrés", 1.0),
            u("Hectares", 1e4), u("Kilomètres carrés", 1e6), u("Pouces carrés", 0.00064516),
            u("Pieds carrés", 0.09290304), u("Acres", 4046.8564224), u("Miles carrés", 2589988.110336),
        ],
    },
    Category {
        name: "Vitesse",
        default: (1, 2),
        units: &[
            u("Mètres par seconde", 1.0), u("Kilomètres par heure", 1.0 / 3.6),
            u("Miles par heure", 0.44704), u("Pieds par seconde", 0.3048),
            u("Nœuds", 1852.0 / 3600.0), u("Mach (niveau de la mer)", 340.3),
        ],
    },
    Category {
        name: "Temps",
        default: (4, 3),
        units: &[
            u("Microsecondes", 1e-6), u("Millisecondes", 1e-3), u("Secondes", 1.0),
            u("Minutes", 60.0), u("Heures", 3600.0), u("Jours", 86400.0),
            u("Semaines", 604800.0), u("Années (365,25 j)", 31557600.0),
        ],
    },
    Category {
        name: "Énergie",
        default: (1, 4),
        units: &[
            u("Électronvolts", 1.602176634e-19), u("Joules", 1.0), u("Kilojoules", 1e3),
            u("Calories", 4.184), u("Kilocalories", 4184.0), u("Wattheures", 3600.0),
            u("Kilowattheures", 3.6e6), u("BTU", 1055.05585262),
        ],
    },
    Category {
        name: "Puissance",
        default: (1, 2),
        units: &[
            u("Watts", 1.0), u("Kilowatts", 1e3), u("Chevaux (métriques)", 735.49875),
            u("Chevaux (US)", 745.6998715822702), u("BTU par minute", 17.584264210333334),
        ],
    },
    Category {
        name: "Données",
        default: (4, 5),
        units: &[
            u("Bits", 0.125), u("Octets", 1.0), u("Kilooctets", 1e3), u("Kibioctets", 1024.0),
            u("Mégaoctets", 1e6), u("Mébioctets", 1048576.0), u("Gigaoctets", 1e9),
            u("Gibioctets", 1073741824.0), u("Téraoctets", 1e12), u("Tébioctets", 1099511627776.0),
            u("Mégabits", 125e3), u("Gigabits", 125e6),
        ],
    },
    Category {
        name: "Pression",
        default: (2, 4),
        units: &[
            u("Pascals", 1.0), u("Kilopascals", 1e3), u("Bars", 1e5), u("Atmosphères", 101325.0),
            u("PSI", 6894.757293168361), u("Millimètres de mercure", 133.322387415),
        ],
    },
    Category {
        name: "Angle",
        default: (0, 1),
        units: &[
            u("Degrés", std::f64::consts::PI / 180.0), u("Radians", 1.0),
            u("Grades", std::f64::consts::PI / 200.0),
        ],
    },
];

pub fn convert(v: f64, from: &Unit, to: &Unit) -> f64 {
    if std::ptr::eq(from, to) {
        return v;
    }
    (v * from.factor + from.offset - to.offset) / to.factor
}

/// 10 chiffres significatifs, notation décimale quand elle reste lisible.
pub fn format(v: f64) -> String {
    // Le bruit des conversions avec décalage (−17,78 °C = 0 °F) n'est pas une valeur.
    if v.abs() < 1e-30 {
        return "0".into();
    }
    let rounded: f64 = format!("{v:.9e}").parse().unwrap_or(v);
    if (1e-6..1e15).contains(&rounded.abs()) {
        crate::real::localize(&format!("{rounded}"))
    } else {
        let s = format!("{rounded:e}");
        crate::real::localize(&if s.contains("e-") { s } else { s.replace('e', "e+") })
    }
}

/// Différence en années, mois, jours, plus le total de jours.
pub fn date_diff(a: NaiveDate, b: NaiveDate) -> (u32, u32, u32, i64) {
    let (a, b) = if a <= b { (a, b) } else { (b, a) };
    let mut months = (b.year() - a.year()) * 12 + b.month() as i32 - a.month() as i32;
    if a.checked_add_months(Months::new(months as u32)).is_none_or(|d| d > b) {
        months -= 1;
    }
    let anchor = a.checked_add_months(Months::new(months.max(0) as u32)).unwrap_or(a);
    let months = months.max(0) as u32;
    (months / 12, months % 12, (b - anchor).num_days() as u32, (b - a).num_days())
}

pub fn date_shift(d: NaiveDate, add: bool, y: u32, m: u32, days: u32) -> Option<NaiveDate> {
    let months = Months::new(y * 12 + m);
    let days = Days::new(days as u64);
    if add {
        d.checked_add_months(months)?.checked_add_days(days)
    } else {
        d.checked_sub_months(months)?.checked_sub_days(days)
    }
}

pub const MONTHS: [&str; 12] = [
    "janvier", "février", "mars", "avril", "mai", "juin", "juillet", "août", "septembre", "octobre",
    "novembre", "décembre",
];

pub fn long_date(d: NaiveDate) -> String {
    let day = ["lundi", "mardi", "mercredi", "jeudi", "vendredi", "samedi", "dimanche"]
        [d.weekday().num_days_from_monday() as usize];
    let first = if d.day() == 1 { "er" } else { "" };
    format!("{day} {}{first} {} {}", d.day(), MONTHS[d.month0() as usize], d.year())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn units() {
        let t = CATEGORIES[2].units;
        assert_eq!(format(convert(100.0, &t[0], &t[1])), "212");
        assert_eq!(format(convert(-40.0, &t[1], &t[0])), "-40");
        let l = CATEGORIES[0].units;
        assert_eq!(format(convert(1.0, &l[11], &l[5])), "1,609344");
        for c in CATEGORIES {
            assert!(c.default.0 < c.units.len() && c.default.1 < c.units.len());
        }
    }

    #[test]
    fn dates() {
        let d = |y, m, d| NaiveDate::from_ymd_opt(y, m, d).unwrap();
        assert_eq!(date_diff(d(2024, 1, 31), d(2024, 3, 1)), (0, 1, 1, 30));
        assert_eq!(date_diff(d(2026, 12, 23), d(2020, 12, 24)), (5, 11, 29, 2190));
        assert_eq!(date_shift(d(2024, 1, 31), true, 0, 1, 0), Some(d(2024, 2, 29)));
        assert_eq!(long_date(d(2026, 12, 23)), "mercredi 23 décembre 2026");
    }
}
