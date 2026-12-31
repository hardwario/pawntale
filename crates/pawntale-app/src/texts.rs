// Copyright (C) 2026 HARDWARIO a.s.
// SPDX-License-Identifier: GPL-3.0-or-later

//! All texts of the interface in every language. A text that is missing in one of them does not compile.
//!
//! To add a language: add it to `Language`, add one more column to the table, and fill in the functions below.
use pawntale_core::{
    Bonus, Ending, Reason, TimeControl,
    shakmaty::{Color, Role},
    start,
};
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default, Serialize, Deserialize)]
pub enum Language {
    #[default]
    English,
    Czech,
}

impl Language {
    pub const ALL: [Self; 2] = [Self::English, Self::Czech];

    pub fn of_system() -> Self {
        let name = sys_locale::get_locale().unwrap_or_default().to_lowercase();
        if name.starts_with("cs") || name.starts_with("sk") { Self::Czech } else { Self::English }
    }

    /// The name of the language in the language itself.
    pub fn name(self) -> &'static str {
        match self {
            Self::English => "English",
            Self::Czech => "Čeština",
        }
    }

    pub fn texts(self) -> &'static Texts {
        match self {
            Self::English => &ENGLISH,
            Self::Czech => &CZECH,
        }
    }
}

macro_rules! texts {
    ($($name:ident: $en:literal, $cs:literal;)*) => {
        pub struct Texts { pub language: Language, $(pub $name: &'static str),* }
        static ENGLISH: Texts = Texts { language: Language::English, $($name: $en),* };
        static CZECH: Texts = Texts { language: Language::Czech, $($name: $cs),* };
        impl Texts {
            /// For the scripts of the tests, which work in every language.
            pub fn by_name(&self, name: &str) -> Option<&'static str> {
                Some(match name { $(stringify!($name) => self.$name,)* _ => return None })
            }
        }
        #[cfg(test)]
        const ALL: &[(&str, &str, &str)] = &[$((stringify!($name), $en, $cs)),*];
    };
}

texts! {
    // Start
    who_plays: "Who are you playing?", "S kým budete hrát?";
    next_to_me: "Someone next to me", "Někdo vedle mě";
    next_to_me_more: "Two players on this computer", "Dva hráči u tohoto počítače";
    nearby: "Someone nearby", "Někdo poblízku";
    nearby_more: "On the same network", "Ve stejné síti";
    far_away: "A friend far away", "Kamarád na dálku";
    far_away_more: "Send an invitation over the internet", "Pošlete pozvánku přes internet";
    computer: "The computer", "Počítač";
    computer_name: "Computer, level {}", "Počítač, úroveň {}";
    computer_more: "Easy first levels, up to Stockfish", "Od snadných úrovní až po Stockfish";
    go_on: "Continue the game", "Pokračovat ve hře";
    clock_label: "Clock:", "Hodiny:";
    change: "Change", "Změnit";
    my_games: "My games", "Moje partie";
    open_file: "Open a file", "Otevřít soubor";
    settings: "Settings", "Nastavení";
    edit_position: "Change the position", "Upravit pozici";
    new_study: "Set up a position", "Postavit pozici";
    home: "Home", "Úvod";
    back: "Back", "Zpět";
    close: "Close", "Zavřít";
    cancel: "Cancel", "Zrušit";
    done: "Done", "Hotovo";
    ok: "OK", "OK";
    made_by: "Made by", "Vytvořilo";

    // The keyboard
    keys: "Keys", "Klávesy";
    keyboard: "Keyboard shortcuts", "Klávesové zkratky";
    keys_more: "The tab key reaches every button. These keys are faster.", "Klávesou Tab se dostanete na každé tlačítko. Tyto klávesy jsou rychlejší.";
    keys_start: "First screen", "Úvodní obrazovka";
    keys_play: "During a game", "Při hře";
    keys_study: "Looking at a game", "Při procházení partie";
    keys_everywhere: "Everywhere", "Všude";
    key_tip: "Key: {}", "Klávesa: {}";
    key_space: "Space", "Mezerník";
    key_home: "Go to the first screen", "Přejít na úvodní obrazovku";
    key_music: "Music on or off", "Zapnout nebo vypnout hudbu";
    key_effects: "Sound effects on or off", "Zapnout nebo vypnout zvukové efekty";
    music_is_on: "Music is on", "Hudba je zapnutá";
    music_is_off: "Music is off", "Hudba je vypnutá";
    effects_are_on: "Sound effects are on", "Zvukové efekty jsou zapnuté";
    effects_are_off: "Sound effects are off", "Zvukové efekty jsou vypnuté";
    key_clock: "Change the clock", "Změnit hodiny";
    key_first: "Start of the game", "Začátek partie";
    key_last: "End of the game", "Konec partie";
    key_write: "Type a move", "Napsat tah";
    key_chat: "Write in the chat", "Psát do chatu";
    key_moves: "Open or close the list of moves", "Otevřít nebo zavřít seznam tahů";
    key_previous: "Previous move", "Předchozí tah";
    key_next: "Next move", "Další tah";
    key_rematch: "Rematch, after the game", "Odveta, po partii";
    key_look: "Look at the game, after its end", "Projít partii, po jejím konci";
    key_play: "Play the moves, or stop", "Přehrávat tahy, nebo zastavit";
    key_frame: "Move pieces with the arrow keys, or stop that", "Táhnout figurami pomocí šipek, nebo s tím skončit";
    key_mark: "Mark a square. Twice in different places: an arrow. Shift is red, Alt is blue.", "Označit pole. Dvakrát na různých místech: šipka. Shift je červená, Alt modrá.";
    key_view: "Change between 2D and 3D", "Přepnout mezi 2D a 3D";
    key_look_around: "Turn and tilt the board", "Natočit a naklonit šachovnici";
    key_arrows: "Move the frame over the board", "Posouvat rámeček po šachovnici";
    key_enter: "Pick up a piece, or put it down", "Vzít figuru, nebo ji položit";
    key_promote: "Choose the new piece when a pawn gets to the end", "Vybrat novou figuru, když pěšec dojde na konec";
    key_walk: "Previous and next move", "Předchozí a další tah";
    key_tools: "Choose a white piece, with Shift a black one", "Vybrat bílou figuru, se Shiftem černou";
    key_put: "Put the chosen piece on the square", "Položit vybranou figuru na pole";
    key_remove: "Remove the piece from the square", "Odebrat figuru z pole";
    key_tab: "Go to the next button, with Shift to the previous one", "Na další tlačítko, se Shiftem na předchozí";
    key_press: "Press the button", "Stisknout tlačítko";
    key_escape: "Close a window, let go of a piece, go back to the board", "Zavřít okno, pustit figuru, vrátit se na šachovnici";

    // Setting up a game
    game_options: "How do you want to play?", "Jak chcete hrát?";
    time: "Time", "Čas";
    no_clock: "No clock", "Bez hodin";
    own_time: "Custom", "Vlastní";
    minutes_each: "Minutes for each player", "Minut pro každého hráče";
    extra_time: "Extra time", "Čas navíc";
    bonus_none: "None", "Žádný";
    bonus_increment: "Added after each move", "Přičte se po tahu";
    bonus_delay: "Delay before the clock runs", "Prodleva, než se hodiny rozběhnou";
    seconds: "Seconds", "Sekund";
    names: "Names", "Jména";
    white: "White", "Bílý";
    black: "Black", "Černý";
    swap: "Swap", "Prohodit";
    start_position: "Starting position", "Výchozí postavení";
    usual: "Usual", "Obvyklé";
    chess960: "Chess960", "Chess960";
    chess960_more: "The pieces in the back row are shuffled, the same way for both sides", "Figury v zadní řadě jsou zamíchané, pro obě strany stejně";
    start_game: "Start the game", "Začít hrát";
    your_colour: "Your colour", "Vaše barva";
    random: "Random", "Náhodně";
    your_name: "Your name", "Vaše jméno";
    level: "Level", "Úroveň";
    level_1: "First steps", "První kroky";
    level_2: "Beginner", "Začátečník";
    level_3: "Learner", "Učedník";
    level_4: "Hobby player", "Rekreační hráč";
    level_5: "Clever player", "Chytrý hráč";
    level_6: "Club beginner", "Začínající v klubu";
    level_7: "Club player", "Klubový hráč";
    level_8: "Strong club player", "Silný klubový hráč";
    level_9: "Master", "Mistr";
    level_10: "Full strength", "Plná síla";
    level_own: "Our own simple player. It makes mistakes on purpose.", "Náš vlastní jednoduchý hráč. Chybuje schválně.";
    level_stockfish: "Stockfish, one of the strongest chess programs", "Stockfish, jeden z nejsilnějších šachových programů";
    level_stockfish_limited: "Stockfish, playing weaker than it can", "Stockfish, hraje slaběji, než umí";
    no_stockfish: "Stockfish was not found, so a simpler player steps in", "Stockfish nebyl nalezen, zastoupí ho jednodušší hráč";
    white_starts: "White starts. Click a piece to see its moves.", "Začíná bílý. Klikněte na figuru a uvidíte její tahy.";

    // During a game
    // For screen readers
    check: "check", "šach";
    empty_square: "empty", "prázdné";
    selected: "selected", "vybráno";
    possible_move: "possible move", "sem lze táhnout";
    to_move_white: "White to move", "Na tahu bílý";
    to_move_black: "Black to move", "Na tahu černý";
    your_move: "Your move", "Jste na tahu";
    thinking: "Thinking", "Přemýšlí";
    turn_board: "Turn board", "Otočit";
    moves: "Moves", "Tahy";
    chat: "Chat", "Chat";
    hide: "Hide", "Skrýt";
    show: "Show", "Zobrazit";
    take_back: "Take back", "Vrátit tah";
    offer_draw: "Offer draw", "Nabídnout remízu";
    claim_draw: "Claim draw", "Prohlásit remízu";
    resign: "Resign", "Vzdát";
    pause: "Pause", "Pauza";
    go_on_short: "Continue", "Pokračovat";
    paused: "The game is paused", "Hra je pozastavená";
    hint: "Hint", "Nápověda";
    type_move: "Type a move, such as e4 or Nf3", "Napište tah, třeba e4 nebo Nf3";
    not_a_move: "This move is not possible", "Tento tah není možný";
    resign_sure: "Do you really want to resign?", "Opravdu se chcete vzdát?";
    leave_sure: "The game is not finished. Do you want to leave it?", "Partie není dohraná. Chcete ji opustit?";
    leave_loses: "Then you lose it. It is saved in My games.", "Tím ji prohrajete. Zůstane uložená v Mých partiích.";
    leave_saved: "It is saved in My games.", "Je uložená v Mých partiích.";
    leave: "Leave", "Opustit";
    stay: "Stay", "Zůstat";
    offers_draw: "{} offers a draw", "{} nabízí remízu";
    draw_offered: "Draw offered", "Remíza nabídnuta";
    draw_declined: "The draw was declined", "Remíza byla odmítnuta";
    accept: "Accept", "Přijmout";
    decline: "Decline", "Odmítnout";
    asks_take_back: "{} would like to take a move back", "{} chce vrátit tah";
    waiting_take_back: "Waiting for an answer", "Čeká se na odpověď";
    take_back_declined: "Taking back was declined", "Vrácení tahu bylo odmítnuto";
    rematch: "Rematch", "Odveta";
    wants_rematch: "{} would like a rematch", "{} chce odvetu";
    rematch_asked: "Rematch offered", "Odveta nabídnuta";
    new_game: "New game", "Nová hra";
    look_at_game: "Look at the game", "Projít partii";
    choose_piece: "Which piece?", "Která figura?";
    skip: "Skip", "Přeskočit";
    earlier_position: "This is an earlier position", "Toto je dřívější pozice";
    back_to_game: "Back to the game", "Zpět do hry";
    in_front: "{} ahead", "Náskok {}";

    // Endings
    playing_on: "Not finished", "Nedohráno";

    // Network
    invite_someone: "Invite someone", "Pozvat hráče";
    visible_as: "You are visible as", "Ostatní vás vidí jako";
    not_visible: "You are not visible to others", "Ostatní vás nevidí";
    captures: "Captures", "Braní";
    near_title: "Nearby", "Poblízku";
    near_more: "Players on your network who have Pawntale open. No internet needed.", "Hráči ve vaší síti, kteří mají otevřený Pawntale. Internet není potřeba.";
    ready_to_play: "Ready to play", "Může hrát";
    playing_now: "Playing now", "Právě hraje";
    invite: "Invite", "Pozvat";
    online: "Online", "Online";
    not_online: "Not online", "Není online";
    busy: "Busy", "Zaneprázdněný";
    open_later: "Finish this game first, then open the other one.", "Nejdřív dohrajte tuto partii, pak otevřete druhou.";
    nobody_here: "Nobody here yet? Both computers must be on the same network. A network for guests often keeps them apart.", "Nikdo tu není? Oba počítače musí být ve stejné síti. Síť pro hosty je často odděluje.";
    nobody_mac: "macOS must allow it too: System Settings, Privacy & Security, Local Network.", "Povolit to musí i macOS: Nastavení systému, Soukromí a zabezpečení, Místní síť.";
    nobody_windows: "If the Windows firewall asks about Pawntale, allow it.", "Pokud se brána Windows Firewall zeptá na Pawntale, povolte ho.";
    looking: "Looking for more players", "Hledám další hráče";
    far_title: "Far away", "Na dálku";
    far_more: "Send this invitation to one friend. It works once, while this window is open. Your friend needs the newest version of Pawntale, too.", "Pošlete tuto pozvánku jednomu kamarádovi. Platí jednou a jen dokud je toto okno otevřené. Kamarád také potřebuje nejnovější verzi Pawntale.";
    create_invitation: "Create an invitation", "Vytvořit pozvánku";
    creating: "Connecting to the internet", "Připojuji se k internetu";
    copy: "Copy", "Kopírovat";
    copied: "Copied", "Zkopírováno";
    scan: "Or let your friend copy the code from this picture.", "Nebo si kód může kamarád načíst z tohoto obrázku.";
    have_code: "I have an invitation", "Mám pozvánku";
    paste_code: "Paste the invitation here", "Sem vložte pozvánku";
    join: "Join", "Připojit se";
    bad_code: "This is not a complete invitation. Copy it once more.", "Tohle není celá pozvánka. Zkopírujte ji znovu.";
    direct_note: "You connect directly, so your friend's computer can see your internet address.", "Spojíte se napřímo, takže počítač kamaráda uvidí vaši internetovou adresu.";
    relay_note: "The connection goes through a relay, which hides your internet address.", "Spojení jde přes prostředníka, který skryje vaši internetovou adresu.";
    played_before: "Played before", "Už jste spolu hráli";
    calling: "Calling {}", "Volám hráče {}";
    invites_you: "{} invites you to a game", "{} vás zve ke hře";
    you_play_white: "You play White", "Hrajete za bílé";
    you_play_black: "You play Black", "Hrajete za černé";
    player: "Player", "Hráč";
    withdrawn: "The invitation was taken back", "Pozvánka byla zrušena";
    no_internet: "The server of Pawntale cannot be reached. Is this computer connected to the internet?", "Server Pawntale není dostupný. Je tento počítač připojený k internetu?";
    own_code: "This is your own invitation. Send it to a friend.", "Tohle je vaše vlastní pozvánka. Pošlete ji kamarádovi.";
    rematch_declined: "The rematch was declined", "Odveta byla odmítnuta";
    too_fast: "Please wait a moment before the next message", "Před další zprávou chvíli počkejte";
    no_connection: "The message was not sent, because the connection is lost", "Zpráva neodešla, protože spojení je přerušené";
    declined: "{} declined the invitation", "{}: pozvánka odmítnuta";
    busy_now: "{} is playing with somebody else", "{} právě hraje s někým jiným";
    not_reached: "The other player could not be reached. Do you both have the newest version of Pawntale?", "Druhého hráče se nepodařilo zastihnout. Máte oba nejnovější verzi Pawntale?";
    code_used: "This invitation is not valid any more", "Tato pozvánka už neplatí";
    other_version: "The other player has a different version of Pawntale", "Druhý hráč má jinou verzi Pawntale";
    no_network: "The network is not available", "Síť není dostupná";
    connection_lost: "The connection was lost. The game waits until both are back.", "Spojení se přerušilo. Partie počká, až budete oba zpátky.";
    connection_back: "Connected again", "Spojení je zpět";
    left_game: "{} has left", "{} odchází";
    claim_win: "Claim the win on time", "Uplatnit výhru na čas";
    wrong_moves: "The other program sent something that does not follow the rules", "Druhý program poslal něco, co neodpovídá pravidlům";
    doubtful_time: "The clock of the other player does not agree with ours", "Hodiny druhého hráče nesouhlasí s našimi";
    chat_with: "Chat with {}", "Chat: {}";
    mute: "Mute", "Ztlumit";
    unmute: "Unmute", "Zrušit ztlumení";
    block: "Block", "Blokovat";
    unblock: "Unblock", "Odblokovat";
    block_sure: "Block {}? The game ends, and this player cannot invite you any more.", "Zablokovat hráče {}? Hra skončí a tento hráč vás už nebude moci pozvat.";
    muted: "Muted", "Ztlumeno";
    message: "Message", "Zpráva";
    send: "Send", "Poslat";
    phrases_only: "Ready-made phrases only", "Jen připravené věty";
    other_phrases_only: "{} can receive ready-made phrases only", "{} může dostávat jen připravené věty";
    phrases: "Ready-made phrases", "Připravené věty";
    phrase_1: "Good luck!", "Hodně štěstí!";
    phrase_2: "Good move!", "Dobrý tah!";
    phrase_3: "Oops", "Jejda";
    phrase_4: "Well played!", "Pěkně zahráno!";
    phrase_5: "I am thinking", "Přemýšlím";
    phrase_6: "Thank you!", "Děkuji!";
    phrase_7: "One more?", "Ještě jednu?";
    phrase_8: "I have to go", "Už musím jít";

    // Library
    no_games: "No games yet. Every game you play is saved here.", "Zatím tu nic není. Každá odehraná partie se uloží sem.";
    search: "Search names, dates, openings", "Hledat jména, data, zahájení";
    nothing_found: "Nothing found", "Nic nenalezeno";
    delete: "Delete", "Smazat";
    delete_sure: "Delete this game?", "Smazat tuto partii?";
    delete_more: "It moves to the folder Deleted, where you can still find it.", "Přesune se do složky Deleted, kde ji ještě najdete.";
    open: "Open", "Otevřít";
    show_folder: "Show the folder", "Ukázat složku";
    choose_game: "Which game?", "Která partie?";
    not_a_game: "This file does not contain a chess game", "Tento soubor neobsahuje šachovou partii";
    too_new: "This file was made by a newer Pawntale", "Tento soubor vytvořil novější Pawntale";
    partly_read: "The game was read only up to a move that is not possible: {}", "Partie se načetla jen po tah, který není možný: {}";
    not_saved: "The file could not be saved", "Soubor se nepodařilo uložit";
    saved_as: "Saved as {}", "Uloženo jako {}";

    // Replay and study
    with_scenes: "Scenes", "Scény";
    move_of: "Move {} of {}", "Tah {} z {}";
    real_time: "Real time", "Skutečný čas";
    fast: "Fast", "Rychle";
    play: "Play", "Přehrát";
    stop: "Stop", "Zastavit";
    first: "First", "Na začátek";
    previous: "Previous", "Předchozí";
    next: "Next", "Další";
    last: "Last", "Na konec";
    save_and_share: "Save and share", "Uložit a sdílet";
    save_own: "Save Pawntale game", "Uložit partii Pawntale";
    export_pgn: "Export PGN", "Exportovat PGN";
    copy_pgn: "Copy PGN", "Kopírovat PGN";
    copy_fen: "Copy position (FEN)", "Kopírovat pozici (FEN)";
    include_chat: "Include the chat in the Pawntale file", "Přidat chat do souboru Pawntale";
    analyse: "Analyse", "Rozbor";
    play_from_here: "Play from here", "Hrát odsud";
    comment: "Comment on this move", "Poznámka k tahu";
    delete_line: "Delete from here", "Smazat odsud";
    make_main: "Make main line", "Udělat hlavní variantu";
    draw_help: "Drag with the right button to draw an arrow. Shift is red, Alt is blue.", "Tažením pravým tlačítkem nakreslíte šipku. Shift je červená, Alt modrá.";
    engine: "Computer analysis", "Počítačový rozbor";
    engine_missing: "No engine found. Choose one in the settings.", "Žádný šachový program nenalezen. Vyberte ho v nastavení.";
    engine_failed: "The engine stopped working", "Šachový program přestal pracovat";
    lines: "Lines", "Varianty";
    review: "Check the whole game", "Projít celou partii";
    reviewing: "Checking move {} of {}", "Kontroluji tah {} z {}";
    better: "Better: {}", "Lepší: {}";
    depth: "Depth {}", "Hloubka {}";
    good_moves: "Good", "Dobré";
    inaccuracies: "Inaccuracies", "Nepřesnosti";
    mistakes: "Mistakes", "Chyby";
    blunders: "Blunders", "Hrubé chyby";
    game_details: "Details", "Údaje";
    event: "Event", "Událost";
    place: "Place", "Místo";
    round: "Round", "Kolo";
    date: "Date", "Datum";
    result: "Result", "Výsledek";

    // Position editor
    editor: "Set up a position", "Postavit pozici";
    editor_help: "Choose a piece and click on squares. Click with the right button to remove.", "Vyberte figuru a klikejte na pole. Pravým tlačítkem figuru odeberete.";
    clear_board: "Clear board", "Vyprázdnit";
    starting_position: "Starting position", "Základní postavení";
    turn_label: "To move", "Na tahu";
    castling: "Castling allowed", "Rošáda povolena";
    short_side: "short", "malá";
    long_side: "long", "velká";
    position_text: "Position as text (FEN)", "Pozice jako text (FEN)";
    analyse_position: "Analyse", "Rozebrat";
    play_position: "Play", "Hrát";
    remove_piece: "Remove", "Odebrat";

    // Settings
    set_players: "Players", "Hráči";
    set_guest: "Name of the second player at this computer", "Jméno druhého hráče u tohoto počítače";
    set_child: "Child profile", "Dětský profil";
    set_child_more: "Only ready-made phrases and emoji in the chat, and the internet address stays hidden.", "V chatu jen připravené věty a obrázky a skrytá internetová adresa.";
    set_board: "Board", "Šachovnice";
    set_turn: "Turn the board after each move when two people share it", "Po tahu otočit šachovnici, když u ní hrají dva";
    set_3d: "Start games in 3D", "Začínat partie ve 3D";
    set_captures: "Captures", "Braní";
    cap_plain: "Plain chess", "Čisté šachy";
    cap_plain_more: "Pieces just move. No characters, no effects, nothing to wait for.", "Figury se jen přesunou. Žádné postavy, žádné efekty, žádné čekání.";
    cap_quick: "Quick scenes", "Krátké scény";
    cap_quick_more: "Pieces come to life and fight. It takes about two seconds.", "Figury ožijí a svedou krátký souboj. Trvá asi dvě vteřiny.";
    cap_cinema: "Cinema mode", "Filmový režim";
    cap_cinema_more: "Every capture is a little film with storms, ice, statues and whirlwinds. You can skip it at any time.", "Každé braní je malý film s bouří, ledem, sochami nebo vichřicí. Kdykoli ho můžete přeskočit.";
    show_preview: "Show me a preview", "Ukázat, jak to vypadá";
    set_cast: "Characters", "Postavy";
    cast_knights: "Knights", "Rytíři";
    cast_samurai: "Samurai", "Samurajové";
    cast_vikings: "Vikings", "Vikingové";
    cast_robots: "Robots", "Roboti";
    cast_legends: "Greek legends", "Řecké báje";
    scenes_question: "How should captures look?", "Jak má vypadat braní?";
    scenes_light: "There are flashes of light in some of these films.", "V některých filmech se obraz zableskne.";
    scenes_calm: "“Less movement” is switched on, so your games are always plain chess.", "Máte zapnuto „Méně pohybu“, takže vaše partie mají vždy čisté šachy.";
    scenes_later: "You can change this later in the settings.", "Později to můžete změnit v nastavení.";
    start_playing: "Start playing", "Začít hrát";
    set_voices: "Voices of the characters", "Hlasy postav";
    set_captures_more: "Games with less than five minutes are always plain chess.", "Partie kratší než pět minut jsou vždy čisté šachy.";
    set_show_moves: "Show where a piece can move", "Ukazovat, kam figura může";
    set_coordinates: "Letters and numbers around the board", "Písmena a čísla kolem šachovnice";
    set_premoves: "Plan a move while the other player thinks", "Připravit tah, zatímco soupeř přemýšlí";
    set_premoves_more: "It is played at once, even if it is not a good move any more.", "Zahraje se hned po soupeřově tahu, i když už to nebude dobrý tah.";
    set_colours: "Colours of the board", "Barvy šachovnice";
    theme_night: "Night", "Noc";
    theme_wood: "Wood", "Dřevo";
    theme_meadow: "Meadow", "Louka";
    theme_contrast: "High contrast", "Vysoký kontrast";
    set_access: "Easier to see", "Lepší čitelnost";
    set_marks: "Mark squares with shapes, not only with colours", "Značit pole i tvarem, nejen barvou";
    set_calm: "Less movement", "Méně pohybu";
    set_letters: "Shortcuts with single letters", "Zkratky jedním písmenem";
    set_size: "Size of texts and buttons", "Velikost textů a tlačítek";
    set_sound: "Sound", "Zvuk";
    set_music: "Background music", "Hudba na pozadí";
    set_music_more: "Calm music for concentration. The game makes it up as it plays, so it never repeats.", "Klidná hudba pro soustředění. Hra ji skládá za běhu, takže se nikdy neopakuje.";
    music_volume: "Volume of the music", "Hlasitost hudby";
    set_effects: "Sound effects", "Zvukové efekty";
    effects_volume: "Volume of the sound effects", "Hlasitost zvukových efektů";
    set_language: "Language", "Jazyk";
    set_network: "Network", "Síť";
    set_reachable: "Connect as soon as Pawntale is open, so that friends can find me", "Připojit se hned po spuštění, aby mě přátelé našli";
    set_visible: "Let players on my network find me", "Ať mě hráči v mé síti najdou";
    set_hide: "Hide my internet address from other players", "Skrýt mou internetovou adresu před ostatními hráči";
    set_hide_more: "Games over the internet then go through a relay. They can be a little slower.", "Hry přes internet pak jdou přes prostředníka. Mohou být o trochu pomalejší.";
    set_privacy: "What others learn about you", "Co se o vás dozví ostatní";
    set_blocked: "Blocked players", "Zablokovaní hráči";
    set_engine: "Chess engine", "Šachový program";
    set_engine_more: "Used for higher levels, hints and analysis. Any program that speaks UCI works.", "Pro vyšší úrovně, nápovědu a rozbor. Funguje každý program, který umí UCI.";
    set_engine_own: "Stockfish that comes with Pawntale", "Stockfish dodaný s Pawntale";
    choose_other: "Choose another", "Vybrat jiný";
    use_own: "Use the included one", "Použít dodaný";
    about: "About Pawntale", "O programu Pawntale";
    about_more: "© 2026 HARDWARIO a.s. Free and open source under the GPL, version 3 or later, without any warranty. No accounts, no tracking.", "© 2026 HARDWARIO a.s. Svobodný program s otevřeným kódem pod licencí GPL verze 3 nebo novější, bez jakékoli záruky. Bez účtů a bez sledování.";
    about_thanks: "Characters made from models by Quaternius and Kay Lousberg. Rules by shakmaty. Strong play by Stockfish. Opening names by lichess.org.", "Postavy vznikly z modelů, které vytvořili Quaternius a Kay Lousberg. Pravidla hlídá shakmaty. Silně hraje Stockfish. Názvy zahájení jsou z lichess.org.";
    on: "On", "Zapnuto";
    off: "Off", "Vypnuto";
}

/// Puts values into a text at the places marked `{}`.
pub fn fill(text: &str, values: &[&str]) -> String {
    let mut parts = text.split("{}");
    let mut out = parts.next().unwrap_or_default().to_owned();
    let mut values = values.iter();
    for p in parts {
        out += values.next().unwrap_or(&"");
        out += p;
    }
    out
}

impl Texts {
    /// Czech has three forms: 1 minuta, 2 minuty, 5 minut.
    pub fn minutes(&self, n: u64) -> String {
        match (self.language, n) {
            (Language::English, 1) => "1 minute".into(),
            (Language::English, _) => format!("{n} minutes"),
            (Language::Czech, 1) => "1 minuta".into(),
            (Language::Czech, 2..=4) => format!("{n} minuty"),
            (Language::Czech, _) => format!("{n} minut"),
        }
    }

    pub fn control(&self, control: Option<TimeControl>) -> String {
        let Some(c) = control else { return self.no_clock.into() };
        let s = c.base.as_secs();
        let base = if s.is_multiple_of(60) { self.minutes(s / 60) } else { format!("{}:{:02} min", s / 60, s % 60) };
        let cs = self.language == Language::Czech;
        match c.bonus {
            Bonus::None if cs => format!("{base} pro každého"),
            Bonus::None => format!("{base} each"),
            Bonus::Increment(d) if cs => format!("{base} + {} s za tah", d.as_secs()),
            Bonus::Increment(d) => format!("{base} + {} s per move", d.as_secs()),
            Bonus::Delay(d) if cs => format!("{base}, prodleva {} s", d.as_secs()),
            Bonus::Delay(d) => format!("{base}, {} s delay", d.as_secs()),
        }
    }

    pub fn reason(&self, reason: Reason) -> &'static str {
        let (en, cs) = match reason {
            Reason::Checkmate => ("checkmate", "mat"),
            Reason::Stalemate => ("stalemate", "pat"),
            Reason::TooFewPieces => ("not enough pieces for a checkmate", "na mat není dost figur"),
            Reason::Fivefold => ("the position came up five times", "pozice se opakovala pětkrát"),
            Reason::SeventyFiveMoves => ("75 moves without progress", "75 tahů bez postupu"),
            Reason::Threefold => ("the position came up three times", "pozice se opakovala třikrát"),
            Reason::FiftyMoves => ("50 moves without progress", "50 tahů bez postupu"),
            Reason::Agreement => ("agreed by both players", "dohoda hráčů"),
            Reason::Resignation => ("resignation", "soupeř se vzdal"),
            Reason::Timeout => ("time", "čas"),
            Reason::TimeoutTooFewPieces => {
                ("time is up, but there are not enough pieces to win", "čas vypršel, ale na výhru není dost figur")
            }
            Reason::Abandoned => ("the other player left", "soupeř odešel"),
            Reason::Unknown => ("", ""),
        };
        if self.language == Language::Czech { cs } else { en }
    }

    /// Such as "Ema won by checkmate". Czech avoids the past tense, because it would need the player's gender.
    pub fn ending(&self, e: Ending, name: impl Fn(Color) -> String) -> String {
        let why = self.reason(e.reason);
        let cs = self.language == Language::Czech;
        let what = match (e.winner, cs) {
            (Some(side), true) => format!("Vyhrává {}", name(side)),
            (Some(side), false) => format!("{} won", name(side)),
            (None, true) => "Remíza".into(),
            (None, false) => "Draw".into(),
        };
        match (why.is_empty(), cs, e.winner, e.reason) {
            (true, ..) => what,
            (_, false, Some(_), Reason::Abandoned) => format!("{what}: {why}"),
            (_, false, Some(_), Reason::Timeout) => format!("{what} on time"),
            (_, false, Some(_), _) => format!("{what} by {why}"),
            (_, false, None, Reason::Stalemate) => format!("{what} by stalemate"),
            _ => format!("{what}: {why}"),
        }
    }

    pub fn level_name(&self, level: u8) -> &'static str {
        [
            self.level_1,
            self.level_2,
            self.level_3,
            self.level_4,
            self.level_5,
            self.level_6,
            self.level_7,
            self.level_8,
            self.level_9,
            self.level_10,
        ][usize::from(level.clamp(1, 10)) - 1]
    }

    pub fn phrases(&self) -> [&'static str; 8] {
        [
            self.phrase_1,
            self.phrase_2,
            self.phrase_3,
            self.phrase_4,
            self.phrase_5,
            self.phrase_6,
            self.phrase_7,
            self.phrase_8,
        ]
    }

    /// Why a position from the editor cannot be played.
    pub fn problem(&self, p: start::Problem) -> &'static str {
        use start::Problem::*;
        let (en, cs) = match p {
            Unreadable => ("This text does not describe a position", "Tento text nepopisuje pozici"),
            Empty => ("The board is empty", "Šachovnice je prázdná"),
            MissingKing => ("Each side needs a king", "Každá strana potřebuje krále"),
            TooManyKings => ("Each side can have only one king", "Každá strana může mít jen jednoho krále"),
            PawnOnEdge => ("Pawns cannot stand in the first or last row", "Pěšci nemohou stát v první a poslední řadě"),
            WrongSideInCheck => ("The side that has just moved is in check", "Strana, která právě táhla, je v šachu"),
            TooManyPieces => ("There are too many pieces", "Figur je příliš mnoho"),
            ImpossibleCheck => ("This check cannot come up in a game", "Takový šach nemůže v partii vzniknout"),
        };
        if self.language == Language::Czech { cs } else { en }
    }

    pub fn piece(&self, role: Role) -> &'static str {
        let (en, cs) = match role {
            Role::Pawn => ("Pawn", "Pěšec"),
            Role::Knight => ("Knight", "Jezdec"),
            Role::Bishop => ("Bishop", "Střelec"),
            Role::Rook => ("Rook", "Věž"),
            Role::Queen => ("Queen", "Dáma"),
            Role::King => ("King", "Král"),
        };
        if self.language == Language::Czech { cs } else { en }
    }

    /// Such as "White pawn". Czech adjectives follow the gender of the piece.
    pub fn piece_of(&self, side: Color, role: Role) -> String {
        let name = self.piece(role).to_lowercase();
        if self.language == Language::English {
            return format!("{} {name}", self.white_or_black(side));
        }
        let ending = if matches!(role, Role::Rook | Role::Queen) { "á" } else { "ý" };
        format!("{}{ending} {name}", side.fold_wb("Bíl", "Čern"))
    }

    fn white_or_black(&self, side: Color) -> &'static str {
        side.fold_wb(self.white, self.black)
    }

    /// What happens in a scene, such as "Rook takes knight!".
    pub fn takes(&self, hero: Role, victim: Role) -> String {
        format!("{} {}!", self.piece(hero), self.captures(victim))
    }

    /// Such as "takes knight".
    pub fn captures(&self, victim: Role) -> String {
        if self.language == Language::English {
            return format!("takes {}", self.piece(victim).to_lowercase());
        }
        let victim = match victim {
            Role::Pawn => "pěšce",
            Role::Knight => "jezdce",
            Role::Bishop => "střelce",
            Role::Rook => "věž",
            Role::Queen => "dámu",
            Role::King => "krále",
        };
        format!("bere {victim}")
    }

    pub fn checkmate(&self) -> &'static str {
        if self.language == Language::Czech { "Šach mat!" } else { "Checkmate!" }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn both_languages_are_complete() {
        for (name, en, cs) in ALL {
            assert!(!en.is_empty() && !cs.is_empty(), "{name}");
            assert_eq!(en.matches("{}").count(), cs.matches("{}").count(), "{name}");
            assert_eq!(en.ends_with('.'), cs.ends_with('.'), "{name}: only whole sentences end with a full stop");
            assert_eq!(en.trim(), *en);
            assert_eq!(cs.trim(), *cs);
        }
    }

    #[test]
    fn numbers_and_endings_read_well() {
        let (en, cs) = (Language::English.texts(), Language::Czech.texts());
        assert_eq!(en.control(Some(TimeControl::minutes(10))), "10 minutes each");
        assert_eq!(cs.control(Some(TimeControl::with_increment(3, 2))), "3 minuty + 2 s za tah");
        assert_eq!(cs.control(Some(TimeControl::with_delay(1, 5))), "1 minuta, prodleva 5 s");
        let name = |c: Color| c.fold_wb("Ema", "Jonas").to_owned();
        let e = |winner, reason| Ending { winner, reason };
        assert_eq!(en.ending(e(Some(Color::White), Reason::Checkmate), name), "Ema won by checkmate");
        assert_eq!(en.ending(e(Some(Color::Black), Reason::Timeout), name), "Jonas won on time");
        assert_eq!(cs.ending(e(Some(Color::White), Reason::Resignation), name), "Vyhrává Ema: soupeř se vzdal");
        assert_eq!(en.ending(e(None, Reason::Agreement), name), "Draw: agreed by both players");
        assert_eq!(cs.ending(e(None, Reason::Unknown), name), "Remíza");
        assert_eq!(fill("Move {} of {}", &["3", "17"]), "Move 3 of 17");
    }
}
