# Wat maakt een lamp donker: het idee klopt, één reparatie kan weg
Korte versie voor de eigenaar, 1-1-2027. Het volledige rapport met alle metingen staat in `console-comparison-darkens.md`. Er is niets aan CMDMX veranderd.

## Het advies
**CMDMX doet dit in de basis goed. Haal één ingewikkelde reparatie eruit en zet er één zin voor in de plaats: blackout en de grand master maken de dimmer van een lamp donker, en heeft een lamp geen dimmer, dan zijn licht zelf.**

- **In gewone situaties doet CMDMX hetzelfde als Eos en grandMA3:** blackout, grand master, fader, shutter en een lamp in de hand. Een LED-bar zonder eigen dimmer gaat bij ons zelfs beter: Eos dimt die dubbel.
- **Eén soort lamp valt erbuiten:** lampen met alleen witte, UV- of amber-leds in een show die met 0.14.0 of ouder is gemaakt. Die blijven branden bij blackout. Dat zijn 30 van de 1779 types in de bibliotheek. *Kerk* heeft ze niet.
- **De reparatie daarvoor is te groot.** *Update from library* geeft zo'n lamp een dimmer en rekent dan elke cue, palette en effect opnieuw uit, zodat alles er hetzelfde uitziet. Geen van de andere tafels doet zoiets. Er kwamen 17 foutmeldingen uit voort, waarvan er
  twee nog open staan.
- **Het kan eenvoudiger.** In een losse kopie heb ik de reparatie weggehaald en de ene zin gebouwd: 700 regels code eruit, 30 erin. Alle 2582 tests van de kern slagen, op 24 na, en die 24 testen alleen de reparatie zelf.
- **Nu is het moment.** De reparatie zit nog in geen enkele release. Niemand raakt iets kwijt.

## Hoe de tafels het doen
| | Eos | grandMA3 | MagicQ | CMDMX |
|---|---|---|---|---|
| Rode LED-lamp bij blackout | donker | donker (grand master op 0; een blackout vond ik niet) | donker, maar in de LTP-stand van het type blijft hij branden | donker |
| Lamp met alleen wit | donker | donker | donker, in de LTP-stand niet | donker, in een oudere show niet |
| Lamp in de hand | doet mee | doet mee | doet mee | doet mee |
| Een lamp erbuiten houden | per lamp | per lamp | per playback | **kan nog niet** |
| Lamp krijgt later een dimmer | komt niet voor | donker in alle cues, zonder melding | donker in alle cues, zonder melding | bij *Update* blijft alles gelijk, bij *Exchange* donker zonder melding |

## Jouw keuzes
**Jouw antwoord (1-1-2027):** je neemt het advies over bij alle vier. De reparatie gaat eruit en de ene zin komt ervoor in de plaats, vóór de volgende release; een lamp buiten de masters houden wordt een instelling per lamp en gaat
mee in die bouw, vóór v1; de melding bij *Exchange* komt na v1; er wordt niets gebouwd tot je de bouwstop opheft, en dan is dit het eerste. De bouwstop is op 2-1-2027 opgeheven voor de stappen die hieruit komen.

**1. Mag de reparatie eruit, met die ene zin ervoor in de plaats?** Dit draait je keuze van 28 december terug, dat een update elke look gelijk houdt.
- Voorbeeld: je opent een oude show met UV-lampen en drukt op blackout. Nu blijven ze branden tot je *Update from library* doet. Straks gaan ze meteen uit, zonder update.
- Wat je ervoor inlevert: in zo'n oude show krijgt die lamp niet vanzelf een dimmer. De update wordt geweigerd zolang een cue zijn licht gebruikt, met de plek erbij. Wil je hem kunnen dimmen, dan haal je hem uit de cues, doe je de update en neem je hem opnieuw op.
- Mijn advies: ja, vóór de volgende release.

**2. Een lamp buiten blackout en grand master houden: nu al bouwen?** Het staat al beschreven, maar zit vast aan het werk aan hazers.
- Voorbeeld: blackout aan het eind van een nummer, en het zaallicht blijft aan.
- Alle drie de tafels hebben dit. Eos en grandMA3 zetten het op de lamp, MagicQ op de playback; pak je daar de lamp in de hand, dan gaat hij alsnog uit.
- Mijn advies: ja, op de lamp, los van de hazers, vóór v1 en samen met keuze 1.

**3. Moet *Exchange* zeggen in welke cues een lamp donker wordt?**
- Voorbeeld: je vervangt een lamp zonder dimmer door een type met dimmer. De kleuren kloppen nog, maar de lamp blijft donker, en dat zie je pas bij de repetitie.
- Geen van de drie tafels meldt het. Hier kunnen wij dus beter zijn, met alleen een melding.
- Mijn advies: ja, maar na v1.

**4. De volgorde van de bouw.** De bouwstop geldt tot beide onderzoeken klaar zijn. Keuze 1 en 2 kunnen daarop wachten, zolang er geen release uitgaat met de reparatie erin.
- Mijn advies: wachten, en het als eerste bouwen zodra je de stop opheft.

## Wat zo blijft
- Alleen een kleur kiezen geeft geen licht; er moet ook intensiteit bij. Eos en grandMA3 doen dat ook zo.
- Blackout laat de shutter staan. Dat doen ze allemaal.
- Lasers, rookmachines en sommige strobes luisteren niet naar blackout. CMDMX waarschuwt daarvoor; bij de andere drie zag ik zo'n waarschuwing niet.

## Wat ik niet weet
- Hoeveel oude shows van anderen zulke lampen hebben.
- Hoe Titan zich gedraagt bij een lamp zonder dimmer.
- Lampen met twee soorten wit of alleen UV zijn op de andere tafels niet geprobeerd, alleen RGB en één keer wit.
