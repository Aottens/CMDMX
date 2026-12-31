# Proefblad: hoe laten andere tafels licht los?
Deel 1 van het onderzoek uit `letting-go-brief.md`, 2026-12-30. Besluiten van de eigenaar, 2026-12-30: **Titan valt af**, grandMA3 komt
ervoor in de plaats; en de proeven doet **een lichter model**, onder leiding van de hoofdsessie. Besluit 2026-12-31: alles draait **op de
Mac mini** waar de hoofdsessie ook op draait, niet op de Windows-pc.

**Drie soorten weten, overal uit elkaar gehouden:** *beschreven* (de maker schrijft het op, met link), *gezien* (in een proef op de Mac mini, in
welke versie, met de opname erbij) en *onbekend*. Dit blad vult alleen *gezien*. Geen van de programma's is tot nu toe gedraaid: de knoppen
komen uit de handleidingen.

## 1. Wie doet wat
- **De eigenaar** downloadt en installeert de drie programma's op de Mac mini, maakt de accounts, aanvaardt de licenties en keurt per
  programma goed dat Claude het mag bedienen.
- **Het model dat de proeven doet** bedient alleen deze drie programma's en doet wat dit blad zegt. Het downloadt en installeert niets, maakt
  geen accounts, aanvaardt geen licenties en stuurt geen licht het netwerk op. Loopt een stap na twee pogingen vast, dan schrijft het op waar
  en gaat door met de volgende proef. Een vak krijgt alleen wat op een opname te zien is; anders "kan niet" met de reden, of "niet gezien".
  Nooit invullen wat aannemelijk lijkt.
- **De hoofdsessie** bekijkt de opnames van proef 2 en 3 zelf, omdat daar de keuze van afhangt, en schrijft deel 2.
- **Geen licht:** de Mac mini hangt niet aan een rig (eigenaar, 2026-12-31). Toch gaat de uitvoer van de programma's alleen naar de Mac
  zelf (127.0.0.1) of staat hij uit; dat wordt vóór de eerste proef nagekeken. De CMDMX-app blijft dicht.
- **Uitwijk:** draait een programma niet op macOS 27, dan gaat alleen dat programma naar de Windows-pc (Windows 11 64-bit, AMD, 32 GB,
  RTX 2070 Super). Daar kan Claude het scherm alleen bedienen vanuit de Claude-app, tabblad Code, niet vanuit een kale terminal
  ([computer use](https://code.claude.com/docs/en/computer-use.md), opgezocht, niet geprobeerd).

**Titan:** de pc-versie start alleen met een Editor AvoKey, T1, T2, T3 of Titan Mobile aan de usb
([handleiding](https://manual.avolites.com/docs/titan-basics/titan-simulator)); een AvoKey is een betaalde usb-sleutel
([Avolites](https://www.avolites.com/avokey/)). Voor Titan blijft dus alleen staan wat de handleiding zegt (de tabel in 3).

## 2. De programma's
| | ChamSys MagicQ PC | ETC Eos (ETCnomad) | grandMA3 onPC |
|---|---|---|---|
| Versie | 1.9.8.3 stable (27-05-2026) | 3.3.11 | 2.5.1.1 |
| Download | [downloads.chamsys.co.uk/magicq](https://downloads.chamsys.co.uk/magicq), 189 MB | [etcconnect.com/Eos-Software](https://www.etcconnect.com/Eos-Software/) | [malighting.com](https://www.malighting.com/downloads/products/grandma3/), `onPC_win_v2.5.1.1.zip` |
| Account nodig | ja | niet vermeld | niet vermeld |
| Kosten | gratis | gratis | gratis |
| Windows | 64-bit; welke versies: niet gevonden | 7 (64-bit), 8, 10, 11; DirectX 11; scherm 1920×1080 | 10 (1803 of later) of 11 (21H2 of later), 64-bit, **niet op Arm**; 8 GB; grafische kaart met Vulkan 1.3 en 2 GB; beheerdersrechten |
| macOS | ja; welke versies: niet gevonden | 13 of later | 14 of later, Apple M1 met 8 kernen of nieuwer, 8 GB |
| Zonder apparaat | "Demo mode": programmeren en afspelen onbeperkt, 64 universes Art-Net/sACN | rol "Offline": bewerken, geen uitvoer naar het netwerk | geen DMX-uitvoer zonder MA-apparaat |
| Niveaus aflezen | venster Outputs, VIEW CHANS, VIEW INT (procenten) | Live (getal per kanaal) | Fixture Sheet, laag Output |

- Bronnen: MagicQ [zonder apparaat](https://docs.chamsys.co.uk/magicq/1.9.9.x/manual/magicq_pc.html), [installeren](https://docs.chamsys.co.uk/magicq/1.9.9.x/manual/installing_drivers.html);
  Eos [ETCnomad](https://www.etcconnect.com/WebDocs/Controls/EosFamilyOnlineHelp/en/Content/02_Eos_Family_Product_Overview_and_Setup/Other_Eos_Family_Products/ETCnomad.htm);
  grandMA3 [eisen](https://help.malighting.com/grandMA3/2.5/HTML/onpc_system_requirements.html), [uitvoer](https://help.malighting.com/grandMA3/2.5/HTML/qsg_output_dmx.html).
- Alle drie bestaan ook voor macOS. De Mac mini van de eigenaar (M2 Pro, 10 kernen, 16 GB, macOS 27) voldoet aan wat grandMA3 vraagt; of
  Eos en MagicQ op macOS 27 draaien staat er niet.
- **Niet zeker voor Eos en grandMA3:** dat ze zonder apparaat geen licht uitsturen is beschreven; dat de niveaus dan toch op het scherm
  meelopen met een fade staat nergens met zoveel woorden. Dat is bij allebei de eerste controle. Lukt die niet, stop dan met dat programma.

## 3. Wat de makers al opschrijven
Gelezen 2026-12-30: Titan-handleiding 19.0, MagicQ 1.9.9.x, Eos 3.3.11, grandMA3 2.5 en de broncode van QLC+ (commit `af2df49`).
"—" = niet beschreven.

| Situatie | Titan | MagicQ | Eos | grandMA3 | QLC+ (broncode) |
|---|---|---|---|---|---|
| 1. Loslaten boven een look die blijft | altijd met een fade, standaard 2 s, per playback in te stellen. Waar het licht heen gaat: — | loslaattijd per stack; "hangt af van of de kanalen op andere playbacks actief zijn", verder — | Off en Release geven de lamp terug aan wat eronder staat ("background"); is er niets, dan fadet hij uit | een reeks gaat uit met de tijden van zijn "OffCue"; een waarde zonder bron gaat naar de standaardwaarde. Of een dimmer naar de look eronder glijdt: — | elke functie fadet elk kanaal van zijn eigen stand naar 0; elke tik wint het hoogste |
| De fader dicht | — | — | *Proportional*: terug naar wat er was; *Intensity Master*: naar 0 | zonder *Soft LTP* zakt de dimmer met de fader naar 0 en **springt** bij het uitgaan naar de waarde eronder; met *Soft LTP* vloeit hij over | schaalt, het hoogste wint |
| Wie wint | dimmers: het hoogste; met de optie *Cross Fade HTP* gaat een look over de andere heen, naar prioriteit. Of prioriteit zonder die optie voor dimmers telt: — | het hoogste van alles; met *All chans controlled LTP* neemt de laatst gestarte look van de hoogste prioriteit de dimmers over | prioriteit 1–10; lijsten laatste-wint, submasters hoogste-wint | prioriteit per reeks, van Super tot Lowest; standaard laatste-wint; hoogste-wint (HTP) is een van de prioriteiten en gaat boven laatste-wint | het hoogste; geen prioriteit |
| 2. Twee na elkaar, verschillende tijden | — | — | geen tijd per look: één loslaattijd in Setup, per gebruiker (standaard 5 s) | — | elk zijn eigen fade, los van elkaar |
| 3. Nieuwe look tijdens het loslaten | — | — | — | — | begint bij het niveau dat de lamp op dat moment heeft |
| 4. De hand tijdens een fade | de hand gaat voor alles behalve *Very High*; tijdens een fade: — | het hoogste wint, de hand telt mee; optie *Programmer overrides HTP chans* | handwaarden gaan voor; tijdens een fade: — | afgespeelde reeksen gaan standaard vóór de hand; met *Freeze* houdt de hand zijn waarden. Tijdens een fade: — | niet gelezen |
| 5. Clear met tijd | getal en dan Clear: de dimmers in de hand faden uit in die tijd. Waarheen: — | getal en dan CLEAR; waarheen: — | Sneak: terug naar wat eronder staat, standaard 5 s | Clear heeft geen tijd; *Program Time* (0–10 s) geeft "alle waardeveranderingen in de programmer" een fade. Of dat ook voor Clear geldt: — | bestaat niet |
| Blind | verandert niets op het toneel; getal en dan Blind zet blind om in live met een fade. Clear in Blind: — | de hand wordt niet uitgestuurd; getal en dan BLIND. Clear in Blind: — | Blind is daar iets anders: opgeslagen gegevens bewerken, geen hand | verbergt de hand; Blind uit zet de handwaarden er weer bij; Program Time geldt niet bij Blind in of uit | bestaat niet |
| 6. Effect op intensiteit loslaten | de fader regelt de grootte van een dimmershape. Bij loslaten: — | effecten kunnen in- en uitfaden; de fader verkleint het effect. Bij loslaten: — | keuze per effect: *Fade by Size* (loopt door en wordt kleiner) of *Stop and Fade* (staat stil en glijdt), elk met een tijd | — | matrix: staat stil en glijdt; EFX: meteen weg |
| 7. Cel van een bar met één dimmer | cellen naast een "master intensity". Bij loslaten: — | een eigen dimmer per cel alleen bij lampen zonder dimmerkanaal | de cel is een percentage van de master. Bij loslaten: — | cellen zijn "subfixtures" van een ouder; hoe hun dimmer zich tot die van de ouder verhoudt: — | niet gelezen |

Bronnen: Titan [afspelen en loslaten](https://manual.avolites.com/docs/cues/cue-playback), [opties](https://manual.avolites.com/docs/cues/playback-options),
[Clear](https://manual.avolites.com/docs/controlling-fixtures), [Blind](https://manual.avolites.com/docs/running-the-show),
[shapes](https://manual.avolites.com/docs/effects/shape-generator). MagicQ [stackopties](https://docs.chamsys.co.uk/magicq/1.9.9.x/manual/cue_stack_settings.html),
[HTP en LTP](https://docs.chamsys.co.uk/magicq/1.9.9.x/manual/advanced_cue_stacks.html), [hand, Clear, Blind](https://docs.chamsys.co.uk/magicq/1.9.9.x/manual/programmer.html),
[afspelen](https://docs.chamsys.co.uk/magicq/1.9.9.x/manual/playback.html), [virtuele dimmer](https://docs.chamsys.co.uk/magicq/1.9.9.x/manual/patching.html).
Eos, alles onder `https://www.etcconnect.com/WebDocs/Controls/EosFamilyOnlineHelp/en/Content/`:
`13_Cue_Playback/01_Playback_Fader_Controls/Releasing_Content_Faders.htm`, `15_Submasters/Releasing_Content_from_a_Submaster.htm`,
`15_Submasters/Submaster_Properties.htm`, `12_Cues_and_Cue_Lists/09_Using_the_Cue_List_Index/Cue_List_Properties.htm`, `08_Manual_Control/Sneak.htm`,
`07_Setup/02_User_Settings/Manual_Timing.htm`, `14_Effects/01_Effects_Editor/About_the_Effects_Editor.htm`, `08_Manual_Control/Multicell_Fixtures.htm`.
grandMA3, alles onder `https://help.malighting.com/grandMA3/2.5/HTML/`: `cue_playback.html` (prioriteit, Soft LTP), `cue_sequence_settings.html`,
`cue_tracking.html` (OffCue), `cue_timing.html`, `operate_programmer.html` (hand, Clear, Blind), `masters_grand_time.html` (Program Time),
`phaser.html`, `qsg_first_patch.html` (subfixtures).
QLC+: `engine/src/genericfader.cpp`, `universe.cpp`, `scene.cpp`, `rgbmatrix.cpp`, `efx.cpp` op https://github.com/mcallegari/qlcplus .

**Wat hieruit al volgt, nog zonder proef:** geen van de vier makers beschrijft wat er gebeurt in situatie 2 en 3, en dat zijn precies de
plekken waar onze fouten zaten. Daar zijn de proeven voor. En grandMA3 beschrijft zelf een sprong, bij een fader die dichtgaat zonder Soft LTP.

## 4. De show, overal dezelfde
Vier dimmers (1–4) en, voor proef 7, één LED-bar met cellen en één dimmer voor de hele bar. Elke look op een eigen fader.

| Look | Inhoud | Prioriteit | Infade | Loslaattijd |
|---|---|---|---|---|
| **Basis** | 1–4 op 40 % | gewoon | 0 | 2 s |
| **Vol** | 1–2 op 100 % | gewoon | 0 | 10 s |
| **Fel** | 1–2 op 100 % | gewoon | 4 s | 10 s |
| **Zacht** | 1–2 op 20 % | hoger | 2 s | 10 s |
| **Donker** | 1–2 op 0 % | hoger | 0 | 10 s |
| **Golf** | alleen een dimmer-effect op 3–4, geen niveau | gewoon | 0 | 10 s |
| **Vol+Golf** | 3–4 op 100 % met hetzelfde effect | gewoon | 0 | 10 s |
| **Bar** | de bar wit op 100 %, cel 1 op 20 % | gewoon | 0 | 10 s |

## 5. Meten
Niet op het oog en niet tellend. Tijdens elke proef legt een script om de halve seconde of vaker het scherm vast, met de tijd in de
bestandsnaam en het niveauvenster in beeld. Na de proef leest het model de getallen af van de beelden op de gevraagde momenten.
- "Op 5 s" is 5 seconden na het laatste beeld waarop het niveau nog niet bewoog. "Tel tot 3" hoeft niet precies: schrijf de echte tijd uit de
  beelden erbij.
- De beelden blijven staan in een map per programma en per proef; elk vak noemt die map.
- Schrijf procenten op; staat er 0–255, schrijf dat erbij.
- Het script maakt en test de hoofdsessie op de Mac, vóór de eerste proef. MagicQ kan ook zonder apparaat Art-Net uitsturen; lukt het binnen
  tien minuten om dat alleen naar de Mac zelf te sturen (127.0.0.1) en daar mee te lezen, dan is dat de meting voor MagicQ en zijn de beelden
  de controle. Naar het netwerk gaat niets.

**Sturen en meten zonder klikken**, per programma. *Beschreven* is dat het bestaat; of het zonder apparaat van de maker werkt is bij Eos en
grandMA3 *onbekend* en hoort bij de eerste controle. Werkt het, dan gaat het vóór klikken: een script geeft de opdracht en schrijft de tijd op.
- **MagicQ:** van buitenaf sturen (OSC, het eigen netwerkprotocol) kan alleen met een apparaat van ChamSys eraan; in Demo mode dus niet.
  Bedienen gaat over het scherm, meten over Art-Net
  ([beperkingen](https://docs.chamsys.co.uk/magicq/1.9.9.x/manual/magicq_pc.html), [OSC](https://docs.chamsys.co.uk/magicq/1.9.9.x/manual/OSC.html)).
- **Eos:** elke regel van de commandoregel kan als OSC-bericht `/eos/cmd` naar binnen, over TCP-poort 3037, die altijd aan staat; Eos stuurt
  de waarde van het gekozen kanaal terug als `/eos/out/active/chan`. Of dat in de rol Offline werkt: onbekend. (Eos-hulp,
  `22_Show_Control/08_OSC/Using_OSC_with_Eos/`, de pagina's `Eos_OSC_Setup.htm` en `OSC_Eos_Control.htm`.)
- **grandMA3:** de meegeleverde Terminal-app geeft de commandoregel van onPC op dezelfde computer (`cmdline 127.0.0.1`); OSC kan dat ook (`/cmd`).
  Een Lua-plugin kan opdrachten geven (`Cmd`) en de waarde van een DMX-adres uitlezen (`GetDMXValue`), dus een hele proef draaien en de
  getallen met de tijd wegschrijven. Of er zonder MA-apparaat waarden zijn om uit te lezen: onbekend.
  ([Terminal](https://help.malighting.com/grandMA3/2.5/HTML/onpc_terminal_app.html), [OSC](https://help.malighting.com/grandMA3/2.5/HTML/remote_inputs_osc.html),
  [Cmd](https://help.malighting.com/grandMA3/2.5/HTML/lua_objectfree_cmd.html), [GetDMXValue](https://help.malighting.com/grandMA3/2.5/HTML/lua_objectfree_getdmxvalue.html))

## 6. De proeven
Zet vóór elke proef alles uit en maak de hand leeg. Vul per programma in.

**1a. Loslaten boven een look die blijft.** Basis aan, Vol aan (lamp 1 staat op 100). Laat Vol los.
Lamp 1 op 0, 5 en 10 s? (Eén lijn naar 40 geeft ± 70 op 5 s; zakken naar 0 en blijven hangen geeft 50 op 5 s en 40 vanaf 6 s.)

    MagicQ:
    Eos:
    grandMA3 (standaard, en nog eens met Basis en Vol op prioriteit HTP):

**1b. Een dimmere look die erboven ligt.** Basis aan, Zacht aan. Staat lamp 1 op 20 of op 40? Staat hij op 40, dan dekt prioriteit hier niet af:
schrijf dat op en sla 1b, 2b en 3b over. Anders: laat Zacht los. Lamp 1 op 0, 5 en 10 s? (Glijdt hij 20 → 30 → 40, springt hij, of wacht hij?)

    MagicQ (eerst zonder, dan met All chans controlled LTP):
    Eos:
    grandMA3:

**1c. De fader dicht in plaats van loslaten.** Basis aan, Zacht aan. Trek de fader van Zacht in ongeveer 5 s naar 0. Lamp 1 halverwege en
aan het eind? Springt hij ergens?

    MagicQ:
    Eos (sub 4 eerst als Proportional, dan als Intensity Master):
    grandMA3 (eerst Soft LTP uit, dan aan):

**2a. Twee na elkaar, verschillende tijden.** Basis aan, Vol aan. Laat Vol los (10 s), tel tot 5, laat Basis los (2 s).
Lamp 1 op 5, 7 en 10 s? (Elk zijn eigen fade geeft 50, 30, 0.)

    MagicQ:
    Eos (met de tijd in het commando: Vol 10 s, Basis 2 s):
    grandMA3:

**2b. Hetzelfde met Zacht.** Basis aan, Zacht aan. Laat Zacht los (10 s), tel tot 5, laat Basis los (2 s). Lamp 1 op 5, 7 en 10 s?

    MagicQ:
    Eos:
    grandMA3:

**3. Een nieuwe look tijdens het loslaten.** Telkens opnieuw: alleen Vol aan, laat Vol los, tel tot 3 (lamp 1 staat rond 70), en start dan:
- **a. Fel** (helderder, komt in 4 s). Wat is het laagste getal dat je ziet? (Begint Fel bij het licht dat er is, dan nooit onder 70; begint hij
  bij 0, dan zakt het eerst tot rond 50.)
- **b. Zacht** (dimmer, komt in 2 s). Waar staat lamp 1 twee seconden na het starten? (Neemt Zacht de lamp over, dan 20; anders rond 50.)
- **c. Donker** (komt in 0 s). Is lamp 1 meteen uit, of loopt de fade door?

      MagicQ    a:            b:            c:
      Eos       a:            b:            c:
      grandMA3  a:            b:            c:

**4. De hand tijdens een fade.** Alleen Vol aan, laat Vol los, tel tot 3, zet lamp 1 met de hand op 10 %. Staat hij meteen op 10, of volgt hij
de fade tot die onder 10 komt? Doe dan, vóór de 10 s om zijn, Clear zonder tijd: wat staat er dan, de rest van de fade of niets?

    MagicQ (schrijf erbij wat Setup, View Settings, Prog, "Programmer overrides HTP chans" zegt):
    Eos:
    grandMA3:

**5a. Clear met een tijd.** Basis aan. Zet met de hand lamp 1 op 100 en lamp 2 op 0. Wat laat lamp 2 zien, 0 of 40? Doe dan Clear met 10 s.
Lamp 1 en lamp 2 op 0, 5 en 10 s? (Glijden naar de look eronder geeft 100 → 70 → 40 en 0 → 20 → 40.)

    MagicQ (10, CLEAR):
    Eos ([Sneak] [Time] [1][0] [Enter]):
    grandMA3 (Program Time aan op 10 s, dan ClearAll; en nog eens met Off Fixture 1 Thru 2):

**5b. Clear in Blind.** Niet voor Eos. Basis aan, Blind aan, lamp 1 met de hand op 100 (verandert er iets op het toneel?), Clear met 10 s
(verandert er iets?), Blind uit.

    MagicQ:
    grandMA3:

**5c. Blind tijdens een Clear.** Niet voor Eos. Basis aan, lamp 1 met de hand op 100, Clear met 10 s, tel tot 3, Blind aan. Wat doet lamp 1 op
het toneel: loopt de fade door, springt hij, staat hij stil? Na die 10 s Blind uit: gebeurt er nog iets?

    MagicQ:
    grandMA3:

**6a. Een effect alleen.** Basis aan, Golf aan. Tussen welke waarden beweegt lamp 3? Laat Golf los. Loopt de golf door terwijl hij kleiner
wordt, staat hij stil en glijdt het licht, of is hij in één keer weg? Waar eindigt lamp 3?

    MagicQ:
    Eos (schrijf erbij welke Exit het effect had; probeer ook de andere):
    grandMA3:

**6b. Een effect met zijn look.** Basis aan, Vol+Golf aan. Laat los op een moment dat lamp 3 laag staat. Wordt lamp 3 daarna nog helderder dan
op het moment van loslaten? Loopt de golf door?

    MagicQ:
    Eos:
    grandMA3:

**7a. Heeft een cel een eigen helderheid?** Zet de bar op 100 % en cel 1 op 20 %. Welke getallen zie je voor de bar en voor cel 1? Kan het niet
(een cel heeft alleen kleur), schrijf dat op en sla 7b en 7c over.

    MagicQ:
    Eos:
    grandMA3:

**7b. De bar loslaten.** Bar aan, laat los. Cel 1 en cel 2 op 0, 5 en 10 s? (Gelijk op: 20 → 10 → 0 en 100 → 50 → 0.)

    Eos:
    grandMA3:

**7c. Een cel in de hand tijdens het loslaten.** Bar aan, laat los, tel tot 3, zet cel 2 met de hand op 50 %. Wat laat cel 2 zien, en de andere
cellen? En als de fade om is?

    Eos:
    grandMA3:

**Verder gezien** (alles wat opviel, ook buiten de proeven):

    MagicQ:
    Eos:
    grandMA3:

## 7. Zo doe je het: MagicQ
Bron voor de knoppen: de [Quick Start](https://docs.chamsys.co.uk/magicq/1.9.9.x/manual/quick_start.html) en de pagina's hierboven. Versie die je draait: ........
- **Nieuwe show:** venster Setup, NEW SHOW, YES, kies "Live (Cue Stack)". Zet de masterfaders open.
- **Patch:** PATCH, CHOOSE DIM/MEDIA, Generic Dimmer, PATCH IT, typ `4 @ 1-1`. Voor de bar: CHOOSE HEAD, zoek een LED-bar met cellen en een
  dimmerkanaal; welke weet ik niet.
- **Niveau:** `1 THRU 4 @ 40 ENTER`, `1 THRU 2 @ FULL ENTER`.
- **Opnemen:** RECORD, dan de S-knop van een lege playback. Daarna CLEAR.
- **Opties van een playback:** drie keer klikken op zijn S-knop (Cue Stack-venster, View Options).
  - Zet bij elke look onder *Fader*: "Fader activates stack" en "Fader releases stack" op No, en laat de fader vol open. Starten doe je dan met
    GO, zodat de infade van de cue telt.
  - Loslaattijd: onder *Activate/Release*, "Release time".
  - Zacht en Donker: onder *Advanced*, "Playback Priority" op High. Voor de tweede poging van 1b ook "All chans controlled LTP" op Yes.
- **Infade:** twee keer klikken op de S-knop opent het Cue Stack-venster; typ de tijd in het veld Fade van de cue.
- **Loslaten:** S-knop van de playback, dan RELEASE. Met een tijd: S, getal, RELEASE.
- **Clear met tijd:** `10` en dan CLEAR. **Blind:** BLIND.
- **Effect:** kies lamp 3 en 4, ADD FX (venster Group of Prog), kies een dimmer-effect. Voor Golf: alleen het effect, geen niveau. Voor
  Vol+Golf: eerst `3 THRU 4 @ FULL ENTER`.
- **Aflezen:** venster Outputs, VIEW CHANS, VIEW INT.

## 8. Zo doe je het: Eos
Alle toetsen staan ook als knoppen op het scherm. Nagelezen in de handleiding: patchen per kanaal, multicell, opnemen op een submaster, Sneak,
de cel en de loslaatknop. Uit ervaring en niet nagelezen: de reeks bij het patchen, `[Sub] [n] [At] [Full]`, `[Effect] [Effect]`. Versie die
je draait: ........
- **Start:** kies de rol Offline.
- **Patch:** `[Patch]`, dan `[1] [Thru] [4] [At] [1] [Enter]`. De bar: `[1][0]`, `{Type}`, kies een lamp met **MC** in de modus (multicell) die
  een master-intensiteit heeft, dan `[1][0] [At] [1][0][1] [Enter]`. Terug met `[Live]`.
- **Eerste controle:** `[1] [At] [Full] [Sneak] [Time] [1][0] [Enter]` in Live. Zie je het getal van kanaal 1 in tien seconden oplopen? Zo nee:
  stop met Eos.
- **Looks zijn submasters.** Niveau zetten: `[1] [Thru] [4] [At] [4][0] [Enter]`. Opnemen: `[Record Only] [Sub] [1] [Enter]`. Hand leeg:
  `[Sneak] [Time] [0] [Enter]`. Basis = sub 1, Vol = 2, Fel = 3, Zacht = 4, Donker = 5, Golf = 6, Vol+Golf = 7, Bar = 8.
- **Aan:** `[Sub] [2] [At] [Full] [Enter]`. Met een infade: `[Sub] [3] [At] [Full] [Sneak] [4] [Enter]`.
- **Loslaten met een tijd:** `[Sub] [2] [At] [0] [Sneak] [1][0] [Enter]` (de fader gaat in 10 s dicht). Probeer bij 1a ook de echte
  loslaatknop: `[Off]` vasthouden en de Load-knop van die fader aanklikken in het venster Faders (`[Tab] [2][8]`). Die gebruikt de tijd uit
  Setup, User, Manual Timing (Release en Off): zet die op 10.
- **Prioriteit en soort fader:** `[Sub] [4] {Properties}`, Priority op 5 (standaard 4), ook voor sub 5. Daar staat ook Master:
  Proportional (standaard) of Intensity Master, voor proef 1c.
- **Clear met tijd:** `[Sneak] [Time] [1][0] [Enter]`.
- **Effect:** open de effectenlijst (`[Effect] [Effect]`), kies of maak een effect op Intensity, en zet het op de kanalen:
  `[3] [Thru] [4] [Effect] [nummer] [Enter]`. Welk kant-en-klaar nummer op intensiteit werkt heb ik niet kunnen nalezen.
- **Cel:** `[1][0] [At] [Full] [Enter]`, dan `[1][0] [.] [1] [At] [2][0] [Enter]`.
- **Aflezen:** Live; rood is een handwaarde.

## 9. Zo doe je het: grandMA3
Bijna alles kan getypt in de commandoregel. Nagelezen in de hulp 2.5 als voorbeeld of syntaxis: nieuwe show, patchen, `Fixture 1 Thru 4 At`,
`Off Sequence 1`, `Go+ Executor 101`, `FaderMaster … At … Fade …`, `CueFade`, `Blind`, de punt voor subfixtures, Program Time, de laag
Output. Afgeleid van een voorbeeld met een ander voorwerp en dus te proberen: `Store Sequence n Cue 1`, `Go+ Sequence n`,
`Assign Sequence n At Page 1.20n`. `ClearAll` staat in de lijst van trefwoorden; zijn pagina heb ik niet gelezen. Versie die je draait: ........
- **Nieuwe show:** het tandwiel links (of F2), Backup, New Show, Check All, New Show. Staat er `Guest` in de commandoregel, log dan in als
  Admin ([Quick Start 01](https://help.malighting.com/grandMA3/2.5/HTML/qsg_new_show_setup.html)).
- **Patch:** tandwiel, Patch. In de wizard: typ `dim` in het filter, kies Generic Dimmer, Mode 0, Select; naam laten staan, Please; aantal
  `4`, Create ([Quick Start 02](https://help.malighting.com/grandMA3/2.5/HTML/qsg_first_patch.html)). De bar: Insert New Fixture, tabblad
  Library, zoek een LED-bar met subfixtures (de regel krijgt een pijl om ze uit te klappen) en een dimmer op de bar zelf; welke weet ik niet.
  Geef hem nummer 10.
- **Vensters:** klik in het lege vlak, Common, Fixture Sheet; zet de lagenbalk aan en kies de laag **Output**. Zet ook Command Line History
  erbij ([Quick Start 03](https://help.malighting.com/grandMA3/2.5/HTML/qsg_first_view.html)).
- **Eerste controle:** `Fixture 1 At 100`. Toont de laag Output 100, zonder MA-apparaat? En loopt het getal mee als je een cue met een fade
  start? Zo nee: stop met grandMA3.
- **Looks zijn reeksen** (sequences) op de faders 201 tot 208. Niveau: `Fixture 1 Thru 4 At 40`. Opnemen: `Store Sequence 1 Cue 1`, dan
  `ClearAll`. Reeks 1 staat al op fader 201; de andere: `Assign Sequence 2 At Page 1.202`, enzovoort. Basis = 1, Vol = 2, Fel = 3, Zacht = 4,
  Donker = 5, Golf = 6, Vol+Golf = 7, Bar = 8.
- **Aan en loslaten:** `Go+ Sequence 2` (werkt dat niet: `Go+ Executor 202`) en `Off Sequence 2`.
- **De fader dicht, voor proef 1c:** `FaderMaster Sequence 4 At 0 Fade 5`; daarna weer open met `FaderMaster Sequence 4 At 100`.
- **Infade:** open het Sequence Sheet van de reeks en zet de fade van cue 1; of, met die reeks geselecteerd, `Cue 1 CueFade 4`.
- **Loslaattijd:** in het Sequence Sheet de regel **OffCue**: zet de in- en de uitfade allebei op de loslaattijd. De OffCue heeft de tijden
  voor het uitgaan; welke van de twee een dimmer gebruikt staat er niet.
- **Instellingen van een reeks:** Assign, dan de knop van de fader, Edit Settings. Zet Zacht en Donker op Priority High. Schrijf van elke
  reeks op wat er staat bij Auto Stop, Soft LTP en Off when Overridden, en laat ze zo, behalve waar een proef iets anders vraagt.
- **De hand:** `Fixture 1 At 10`. Leegmaken: `ClearAll`.
- **Clear met tijd:** grandMA3 heeft die niet. Zet in het menu Master Controls de master Program Time op 10 s en tik Prog Time aan (groen
  merkje), dan `ClearAll`. Zet Prog Time daarna weer uit.
- **Blind:** `Blind` (aan en uit).
- **Effect:** een dimmer-phaser op lamp 3 en 4 volgens [de hulp](https://help.malighting.com/grandMA3/2.5/HTML/phaser_create_dimmer.html)
  (stap 1 op 0, stap 2 op Full), en dan opnemen als reeks 6. Voor reeks 7: hetzelfde, met in stap 1 het niveau 100 erbij als de hulp dat toelaat;
  schrijf op hoe het is gedaan.
- **Cel:** `Fixture 10. At 100` (de punt neemt de bar met al zijn cellen), dan `Fixture 10.1 At 20`.
- **Aflezen:** Fixture Sheet, laag Output.

## 10. Wat er terugkomt
Het ingevulde blad, per programma de versie, de mappen met beelden, en per programma wat vastliep.
