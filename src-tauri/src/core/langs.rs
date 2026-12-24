// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Waseem Anjum
//! Which languages a font can set. A language counts when every sample letter is present.
use std::collections::HashSet;

/// Name and the letters beyond basic Latin that its everyday spelling needs.
/// A leading `=` means the letters stand alone and basic Latin is not required.
/// The position in this list is stored in the index, so only add to the end.
pub const LANGUAGES: &[(&str, &str)] = &[
    ("English", ""),
    ("French", "àâæçéèêëîïôœùûüÿÀÂÇÉÈÊËÎÏÔŒÙÛÜ"),
    ("German", "äöüßÄÖÜ"),
    ("Spanish", "áéíñóúü¿¡ÁÉÍÑÓÚÜ"),
    ("Portuguese", "ãáàâçéêíõóôúÃÁÀÂÇÉÊÍÕÓÔÚ"),
    ("Italian", "àèéìòùÀÈÉÌÒÙ"),
    ("Dutch", "ëïéóöüËÏÉÓÖÜ"),
    ("Danish and Norwegian", "æøåÆØÅ"),
    ("Swedish", "åäöéÅÄÖÉ"),
    ("Finnish", "äöåÄÖÅ"),
    ("Icelandic", "áðéíóúýþæöÁÐÉÍÓÚÝÞÆÖ"),
    ("Polish", "ąćęłńóśźżĄĆĘŁŃÓŚŹŻ"),
    ("Czech", "áčďéěíňóřšťúůýžÁČĎÉĚÍŇÓŘŠŤÚŮÝŽ"),
    ("Slovak", "áäčďéíĺľňóôŕšťúýžÁÄČĎÉÍĹĽŇÓÔŔŠŤÚÝŽ"),
    ("Hungarian", "áéíóöőúüűÁÉÍÓÖŐÚÜŰ"),
    ("Romanian", "ăâîșțĂÂÎȘȚ"),
    ("Croatian and Slovenian", "čćđšžČĆĐŠŽ"),
    ("Turkish", "çğıöşüÇĞİÖŞÜ"),
    ("Estonian", "äõöüšžÄÕÖÜŠŽ"),
    ("Latvian", "āčēģīķļņšūžĀČĒĢĪĶĻŅŠŪŽ"),
    ("Lithuanian", "ąčęėįšųūžĄČĘĖĮŠŲŪŽ"),
    ("Welsh", "âêîôûŵŷÂÊÎÔÛŴŶ"),
    ("Catalan", "àçèéíïòóúü·ÀÇÈÉÍÏÒÓÚÜ"),
    ("Maltese", "ċġħżĊĠĦŻ"),
    ("Azerbaijani", "çəğıöşüÇƏĞİÖŞÜ"),
    ("Vietnamese", "ăâđêôơưạảấầẩẫậắằẳẵặẹẻẽếềểễệỉịọỏốồổỗộớờởỡợụủứừửữựỳỵỷỹĂÂĐÊÔƠƯ"),
    ("Russian", "=абвгдеёжзийклмнопрстуфхцчшщъыьэюяАБВГДЕЁЖЗИЙКЛМНОПРСТУФХЦЧШЩЪЫЬЭЮЯ"),
    ("Ukrainian", "=абвгґдеєжзиіїйклмнопрстуфхцчшщьюяҐЄІЇ"),
    ("Bulgarian", "=абвгдежзийклмнопрстуфхцчшщъьюяАБВГДЕЖЗ"),
    ("Serbian", "=абвгдђежзијклљмнњопрстћуфхцчџшЂЈЉЊЋЏ"),
    ("Kazakh", "=аәбвгғдеёжзийкқлмнңоөпрстуұүфхһцчшщъыіьэюя"),
    ("Greek", "=αβγδεζηθικλμνξοπρστυφχψωςάέήίόύώϊϋΐΰΑΒΓΔΕΖΗΘΙΚΛΜΝΞΟΠΡΣΤΥΦΧΨΩΆΈΉΊΌΎΏ"),
    ("Armenian", "=աբգդեզէըթժիլխծկհձղճմյնշոչպջռսվտրցւփքօֆ"),
    ("Georgian", "=აბგდევზთიკლმნოპჟრსტუფქღყშჩცძწჭხჯჰ"),
    ("Hebrew", "=אבגדהוזחטיכלמנסעפצקרשתךםןףץ"),
    ("Arabic", "=ابتثجحخدذرزسشصضطظعغفقكلمنهويءآأؤإئةى"),
    ("Persian", "=ابپتثجچحخدذرزژسشصضطظعغفقکگلمنوهی"),
    ("Urdu", "=ابپتٹثجچحخدڈذرڑزژسشصضطظعغفقکگلمنںوہھیے"),
    ("Hindi", "=अआइईउऊएऐओऔकखगघचछजझटठडढणतथदधनपफबभमयरलवशषसहािीुूेैोौंँ्"),
    ("Bengali", "=অআইঈউঊএঐওঔকখগঘচছজঝটঠডঢণতথদধনপফবভমযরলশষসহািীুূেৈোৌ্"),
    ("Punjabi", "=ਅਆਇਈਉਊਏਐਓਔਕਖਗਘਚਛਜਝਟਠਡਢਣਤਥਦਧਨਪਫਬਭਮਯਰਲਵਸਹ"),
    ("Gujarati", "=અઆઇઈઉઊએઐઓઔકખગઘચછજઝટઠડઢણતથદધનપફબભમયરલવશષસહ"),
    ("Tamil", "=அஆஇஈஉஊஎஏஐஒஓஔகஙசஞடணதநபமயரலவழளறன"),
    ("Telugu", "=అఆఇఈఉఊఎఏఐఒఓఔకఖగఘచఛజఝటఠడఢణతథదధనపఫబభమయరలవశషసహ"),
    ("Kannada", "=ಅಆಇಈಉಊಎಏಐಒಓಔಕಖಗಘಚಛಜಝಟಠಡಢಣತಥದಧನಪಫಬಭಮಯರಲವಶಷಸಹ"),
    ("Malayalam", "=അആഇഈഉഊഎഏഐഒഓഔകഖഗഘചഛജഝടഠഡഢണതഥദധനപഫബഭമയരലവശഷസഹ"),
    ("Sinhala", "=අආඇඈඉඊඋඌඑඒඔඕකඛගඝචජටඩණතථදධනපඵබභමයරලවශෂසහ"),
    ("Thai", "=กขคงจฉชซญฐณดตถทธนบปผฝพฟภมยรลวศษสหอฮะาิีึืุูเแโใไ่้"),
    ("Lao", "=ກຂຄງຈສຊຍດຕຖທນບປຜຝພຟມຢຣລວຫອຮະາິີຸູເແໂໃໄ"),
    ("Khmer", "=កខគឃងចឆជឈញដឋឌឍណតថទធនបផពភមយរលវសហឡអ"),
    ("Burmese", "=ကခဂဃငစဆဇဈညဋဌဍဎဏတထဒဓနပဖဗဘမယရလဝသဟဠအ"),
    ("Amharic", "=ሀለሐመሠረሰሸቀበተቸኀነኘአከኸወዐዘዠየደጀገጠጨጰጸፀፈፐ"),
    ("Japanese", "=あいうえおかきくけこさしすせそたちつてとなにぬねのんアイウエオカキクケコン日本語文字一人大年東京"),
    ("Korean", "=가나다라마바사아자차카타파하한국어글"),
    ("Chinese, simplified", "=的一是不了在人有我他这中大来上国个们说汉语"),
    ("Chinese, traditional", "=的一是不了在人有我他這中大來上國個們說漢語"),
];

const _: () = assert!(LANGUAGES.len() <= 128);

/// A bit for each supported language.
pub fn supported(cover: &HashSet<u32>) -> u128 {
    let latin = ('a'..='z').chain('A'..='Z').all(|c| cover.contains(&(c as u32)));
    LANGUAGES
        .iter()
        .enumerate()
        .filter(|(_, (_, letters))| match letters.strip_prefix('=') {
            Some(own) => own.chars().all(|c| cover.contains(&(c as u32))),
            None => latin && letters.chars().all(|c| cover.contains(&(c as u32))),
        })
        .fold(0, |bits, (i, _)| bits | 1 << i)
}

/// A line the font can really show, for fonts that have no Latin letters.
pub fn native_sample(bits: u128) -> Option<&'static str> {
    const SAMPLES: &[(&str, &str)] = &[
        ("Arabic", "الخط الجميل يزيد الحق وضوحا"),
        ("Persian", "خط زیبا به نوشته جان می‌دهد"),
        ("Urdu", "خوبصورت خط تحریر کی جان ہے"),
        ("Hebrew", "כתב יפה נעים לעין"),
        ("Hindi", "सुंदर अक्षर मन को भाते हैं"),
        ("Bengali", "সুন্দর অক্ষর মন ভরায়"),
        ("Tamil", "அழகான எழுத்து"),
        ("Telugu", "అందమైన అక్షరాలు"),
        ("Gujarati", "સુંદર અક્ષર"),
        ("Punjabi", "ਸੋਹਣੇ ਅੱਖਰ"),
        ("Kannada", "ಸುಂದರ ಅಕ್ಷರ"),
        ("Malayalam", "മനോഹരമായ അക്ഷരം"),
        ("Sinhala", "ලස්සන අකුරු"),
        ("Thai", "ตัวอักษรที่สวยงาม"),
        ("Lao", "ຕົວອັກສອນ"),
        ("Khmer", "អក្សរស្អាត"),
        ("Burmese", "လှပသောစာလုံး"),
        ("Amharic", "ውብ ፊደላት"),
        ("Armenian", "գեղեցիկ տառեր"),
        ("Georgian", "ლამაზი ასოები"),
        ("Greek", "όμορφα γράμματα"),
        ("Russian", "красивые буквы"),
        ("Japanese", "美しい文字の見本"),
        ("Korean", "아름다운 글자"),
        ("Chinese, simplified", "这是中文字体"),
        ("Chinese, traditional", "這是中文字體"),
    ];
    SAMPLES
        .iter()
        .find(|(name, _)| {
            LANGUAGES
                .iter()
                .position(|l| l.0 == *name)
                .is_some_and(|i| bits & 1 << i != 0)
        })
        .map(|s| s.1)
}

#[cfg(test)]
mod tests {
    use super::*;
    fn cover(s: &str) -> HashSet<u32> {
        s.chars().map(|c| c as u32).collect()
    }
    #[test]
    fn needs_every_letter() {
        let az: String = ('a'..='z').chain('A'..='Z').collect();
        assert_eq!(supported(&cover(&az)), 1);
        let bits = supported(&cover(&format!("{az}äöüßÄÖÜ")));
        assert_eq!(bits, 0b101);
        assert_eq!(supported(&cover("abc")), 0);
    }
    #[test]
    fn scripts_do_not_need_latin() {
        let i = LANGUAGES.iter().position(|l| l.0 == "Hebrew").unwrap();
        let bits = supported(&cover(&LANGUAGES[i].1[1..]));
        assert_eq!(bits, 1 << i);
        assert!(native_sample(bits).unwrap().contains('ב'));
    }
}
