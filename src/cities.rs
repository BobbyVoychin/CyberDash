// Copyright (C) 2026 Bobby Voychin
// SPDX-License-Identifier: GPL-3.0-only

//! The country of each city in Windows' own list of time zones, which names cities only. Kept here,
//! so nothing is asked for it.

/// Written as the search for towns writes them. Where that has no country, the name of the land.
/// "Kiev" and "Nur-Sultan" are from older lists.
const COUNTRIES: &[(&str, &str)] = &[
    ("Afghanistan", "Kabul"),
    ("Argentina", "City of Buenos Aires"),
    ("Armenia", "Yerevan"),
    ("Australia", "Adelaide; Brisbane; Canberra; Darwin; Eucla; Hobart; Lord Howe Island; Melbourne; Perth; Sydney"),
    ("Austria", "Vienna"),
    ("Azerbaijan", "Baku"),
    ("Bangladesh", "Dhaka"),
    ("Belarus", "Minsk"),
    ("Belgium", "Brussels"),
    ("Bolivia", "La Paz"),
    ("Bosnia and Herzegovina", "Sarajevo"),
    ("Brazil", "Araguaina; Brasilia; Cuiaba; Fortaleza; Manaus; Rio Branco; Salvador"),
    ("Bulgaria", "Sofia"),
    ("Canada", "Calgary; Edmonton; Manitoba; Newfoundland; Saskatchewan; Toronto; Vancouver; Winnipeg; Yukon"),
    ("Chile", "Easter Island; Punta Arenas; Santiago"),
    ("China", "Beijing; Chongqing; Shanghai; Urumqi"),
    ("Colombia", "Bogota"),
    ("Croatia", "Zagreb"),
    ("Cuba", "Havana"),
    ("Czechia", "Prague"),
    ("Denmark", "Copenhagen"),
    ("Ecuador", "Quito"),
    ("Egypt", "Cairo"),
    ("Estonia", "Tallinn"),
    ("Finland", "Helsinki"),
    ("France", "Lyon; Paris"),
    ("French Guiana", "Cayenne"),
    ("French Polynesia", "Marquesas Islands"),
    ("Gaza Strip", "Gaza"),
    ("Georgia", "Tbilisi"),
    ("Germany", "Berlin; Frankfurt; Munich"),
    ("Greece", "Athens"),
    ("Guyana", "Georgetown"),
    ("Hungary", "Budapest"),
    ("Iceland", "Reykjavik"),
    ("India", "Bangalore; Chennai; Delhi; Kolkata; Mumbai; New Delhi"),
    ("Indonesia", "Jakarta"),
    ("Iran", "Tehran"),
    ("Iraq", "Baghdad"),
    ("Ireland", "Dublin"),
    ("Israel", "Jerusalem"),
    ("Italy", "Rome"),
    ("Japan", "Osaka; Sapporo; Tokyo"),
    ("Jordan", "Amman"),
    ("Kazakhstan", "Astana; Nur-Sultan"),
    ("Kenya", "Nairobi"),
    ("Kiribati", "Kiritimati Island"),
    ("Kyrgyzstan", "Bishkek"),
    ("Latvia", "Riga"),
    ("Lebanon", "Beirut"),
    ("Liberia", "Monrovia"),
    ("Libya", "Tripoli"),
    ("Lithuania", "Vilnius"),
    ("Malaysia", "Kuala Lumpur"),
    ("Mauritius", "Port Louis"),
    ("Mexico", "Baja California; Chetumal; Guadalajara; Mazatlan; Mexico City; Monterrey"),
    ("Moldova", "Chisinau"),
    ("Mongolia", "Hovd; Ulaanbaatar"),
    ("Morocco", "Casablanca"),
    ("Myanmar", "Yangon (Rangoon)"),
    ("Namibia", "Windhoek"),
    ("Nepal", "Kathmandu"),
    ("New Zealand", "Auckland; Chatham Islands; Wellington"),
    ("North Korea", "Pyongyang"),
    ("North Macedonia", "Skopje"),
    ("Oman", "Muscat"),
    ("Pakistan", "Islamabad; Karachi"),
    ("Papua New Guinea", "Bougainville Island; Port Moresby"),
    ("Paraguay", "Asuncion"),
    ("Peru", "Lima"),
    ("Poland", "Warsaw"),
    ("Portugal", "Azores; Lisbon"),
    ("Puerto Rico", "San Juan"),
    ("Republic of Türkiye", "Istanbul"),
    ("Romania", "Bucharest"),
    (
        "Russia",
        "Anadyr; Astrakhan; Barnaul; Chita; Chokurdakh; Ekaterinburg; Gorno-Altaysk; Irkutsk; Izhevsk; Kaliningrad; Krasnoyarsk; Magadan; Moscow; Novosibirsk; Omsk; Petropavlovsk-Kamchatsky; Petropavlovsk-Kamchatsky - Old; Sakhalin; Samara; Saratov; St. Petersburg; Tomsk; Ulyanovsk; Vladivostok; Volgograd; Yakutsk",
    ),
    ("Saudi Arabia", "Riyadh"),
    ("Serbia", "Belgrade"),
    ("Slovakia", "Bratislava"),
    ("Slovenia", "Ljubljana"),
    ("South Africa", "Pretoria"),
    ("South Korea", "Seoul"),
    ("South Sudan", "Juba"),
    ("Spain", "Barcelona; Madrid"),
    ("Sri Lanka", "Sri Jayawardenepura"),
    ("Sudan", "Khartoum"),
    ("Sweden", "Stockholm"),
    ("Switzerland", "Bern; Zurich"),
    ("Syria", "Damascus"),
    ("São Tomé and Príncipe", "Sao Tome"),
    ("Taiwan", "Taipei"),
    ("Thailand", "Bangkok"),
    ("The Netherlands", "Amsterdam"),
    ("Tonga", "Nuku'alofa"),
    ("Turkmenistan", "Ashgabat"),
    ("Ukraine", "Kiev; Kyiv"),
    ("United Arab Emirates", "Abu Dhabi; Dubai"),
    ("United Kingdom", "Edinburgh; London; Manchester"),
    (
        "United States",
        "Alaska; Aleutian Islands; Arizona; Boston; Chicago; Dallas; Denver; Hawaii; Houston; Indiana (East); Los Angeles; Miami; New York; San Francisco; Seattle",
    ),
    ("Uruguay", "Montevideo"),
    ("Uzbekistan", "Tashkent"),
    ("Venezuela", "Caracas"),
    ("Vietnam", "Hanoi"),
    ("West Bank", "Hebron"),
    ("Zimbabwe", "Harare"),
];

/// "London, United Kingdom" of "London". What is a country or an island of its own, such as "Fiji",
/// and what is not known, such as a name in another language, stays as it is.
pub fn with_country(city: &str, zone: &str) -> String {
    let country = match (city, zone) {
        // the only name in the list twice
        ("La Paz", "Mountain Standard Time (Mexico)") => Some("Mexico"),
        _ => COUNTRIES.iter().find(|(_, cities)| cities.split("; ").any(|c| c == city)).map(|(country, _)| *country),
    };
    country.map_or(city.to_string(), |c| format!("{city}, {c}"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_city_gets_its_country_once() {
        for (city, zone, whole) in [
            ("London", "GMT Standard Time", "London, United Kingdom"),
            ("Dublin", "GMT Standard Time", "Dublin, Ireland"),
            ("La Paz", "SA Western Standard Time", "La Paz, Bolivia"),
            ("La Paz", "Mountain Standard Time (Mexico)", "La Paz, Mexico"),
            ("Fiji", "Fiji Standard Time", "Fiji"),
            ("Singapore", "Singapore Standard Time", "Singapore"),
            ("Londres", "GMT Standard Time", "Londres"),
            ("London, Ontario, Canada", "Eastern Standard Time", "London, Ontario, Canada"),
        ] {
            assert_eq!(with_country(city, zone), whole);
        }
        let mut all: Vec<_> = COUNTRIES.iter().flat_map(|(_, cities)| cities.split("; ")).collect();
        all.sort_unstable();
        assert!(all.windows(2).all(|w| w[0] != w[1]), "a city in two countries");
    }
}
