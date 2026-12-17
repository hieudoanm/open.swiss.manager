//! Minimal standard-chess position and SAN validation used by the PGN module.
//!
//! This is intentionally internal: it implements ordinary chess only (not
//! variants) and exists so imported movetext can be validated without sending
//! annotations through a lossy token pipeline.

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Side {
    White,
    Black,
}

impl Side {
    pub fn opposite(self) -> Self {
        match self {
            Self::White => Self::Black,
            Self::Black => Self::White,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PieceKind {
    Pawn,
    Knight,
    Bishop,
    Rook,
    Queen,
    King,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Piece {
    side: Side,
    kind: PieceKind,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ChessMove {
    pub from: usize,
    pub to: usize,
    pub promotion: Option<PieceKind>,
    pub en_passant: bool,
    pub castle: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CheckSuffix {
    Check,
    Mate,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Position {
    board: [Option<Piece>; 64],
    pub turn: Side,
    castling: u8,
    ep: Option<usize>,
    pub fullmove: u32,
}

const WHITE_KINGSIDE: u8 = 1;
const WHITE_QUEENSIDE: u8 = 2;
const BLACK_KINGSIDE: u8 = 4;
const BLACK_QUEENSIDE: u8 = 8;

fn idx(file: usize, rank: usize) -> usize {
    rank * 8 + file
}

fn file(square: usize) -> usize {
    square % 8
}

fn rank(square: usize) -> usize {
    square / 8
}

fn on_board(file: isize, rank: isize) -> bool {
    (0..8).contains(&file) && (0..8).contains(&rank)
}

fn square_from_name(input: &str) -> Option<usize> {
    let bytes = input.as_bytes();
    if bytes.len() != 2 {
        return None;
    }
    let file = bytes[0].wrapping_sub(b'a');
    let rank = bytes[1].wrapping_sub(b'1');
    if file < 8 && rank < 8 {
        Some(idx(file as usize, rank as usize))
    } else {
        None
    }
}

impl Position {
    pub fn initial() -> Self {
        Self::from_fen("rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR w KQkq - 0 1")
            .expect("standard initial FEN is valid")
    }

    pub fn from_fen(fen: &str) -> Result<Self, String> {
        let fields: Vec<&str> = fen.split_whitespace().collect();
        if fields.len() != 6 {
            return Err(
                "FEN must contain exactly board, turn, castling, en-passant, halfmove, and fullmove fields".into(),
            );
        }
        let rows: Vec<&str> = fields[0].split('/').collect();
        if rows.len() != 8 {
            return Err("FEN board must contain exactly eight ranks".into());
        }
        let mut board = [None; 64];
        for (row_index, row) in rows.iter().enumerate() {
            let rank = 7 - row_index;
            let mut file = 0usize;
            for ch in row.chars() {
                if ch.is_ascii_digit() {
                    let empty = ch.to_digit(10).unwrap_or(0) as usize;
                    if empty == 0 || empty > 8 {
                        return Err(format!("invalid empty-square count '{}' in FEN", ch));
                    }
                    file += empty;
                    continue;
                }
                if file >= 8 {
                    return Err("too many squares in a FEN rank".into());
                }
                let side = if ch.is_ascii_uppercase() {
                    Side::White
                } else {
                    Side::Black
                };
                let kind = match ch.to_ascii_lowercase() {
                    'p' => PieceKind::Pawn,
                    'n' => PieceKind::Knight,
                    'b' => PieceKind::Bishop,
                    'r' => PieceKind::Rook,
                    'q' => PieceKind::Queen,
                    'k' => PieceKind::King,
                    other => return Err(format!("unknown FEN piece '{}'", other)),
                };
                if kind == PieceKind::Pawn && (rank == 0 || rank == 7) {
                    return Err("pawns may not occupy the first or eighth rank in FEN".into());
                }
                board[idx(file, rank)] = Some(Piece { side, kind });
                file += 1;
            }
            if file != 8 {
                return Err("each FEN rank must describe exactly eight squares".into());
            }
        }
        let turn = match fields[1] {
            "w" => Side::White,
            "b" => Side::Black,
            other => return Err(format!("invalid FEN active color '{}'", other)),
        };
        let mut castling = 0u8;
        if fields[2] != "-" {
            let mut previous_order = None;
            for ch in fields[2].chars() {
                let order = match ch {
                    'K' => {
                        if castling & WHITE_KINGSIDE != 0 {
                            return Err("duplicate FEN castling right 'K'".into());
                        }
                        castling |= WHITE_KINGSIDE;
                        0
                    }
                    'Q' => {
                        if castling & WHITE_QUEENSIDE != 0 {
                            return Err("duplicate FEN castling right 'Q'".into());
                        }
                        castling |= WHITE_QUEENSIDE;
                        1
                    }
                    'k' => {
                        if castling & BLACK_KINGSIDE != 0 {
                            return Err("duplicate FEN castling right 'k'".into());
                        }
                        castling |= BLACK_KINGSIDE;
                        2
                    }
                    'q' => {
                        if castling & BLACK_QUEENSIDE != 0 {
                            return Err("duplicate FEN castling right 'q'".into());
                        }
                        castling |= BLACK_QUEENSIDE;
                        3
                    }
                    other => return Err(format!("invalid FEN castling right '{}'", other)),
                };
                if previous_order.is_some_and(|previous| previous >= order) {
                    return Err("FEN castling rights must use KQkq order without duplicates".into());
                }
                previous_order = Some(order);
            }
        }
        let ep = if fields[3] == "-" {
            None
        } else {
            let square = square_from_name(fields[3])
                .ok_or_else(|| format!("invalid FEN en-passant square '{}'", fields[3]))?;
            let expected_rank = if turn == Side::White { 5 } else { 2 };
            if rank(square) != expected_rank {
                return Err("FEN en-passant square is on the wrong rank".into());
            }
            Some(square)
        };
        if fields[4].parse::<u32>().is_err() {
            return Err("invalid FEN halfmove clock".into());
        }
        let fullmove = fields[5]
            .parse::<u32>()
            .ok()
            .filter(|n| *n > 0)
            .ok_or_else(|| "invalid FEN fullmove number".to_string())?;
        let position = Self {
            board,
            turn,
            castling,
            ep,
            fullmove,
        };
        position.validate_kings()?;
        position.validate_castling_rights()?;
        position.validate_en_passant()?;
        Ok(position)
    }

    fn validate_kings(&self) -> Result<(), String> {
        let white = self.count_kind(Side::White, PieceKind::King);
        let black = self.count_kind(Side::Black, PieceKind::King);
        if white != 1 || black != 1 {
            return Err("position must contain exactly one white king and one black king".into());
        }
        for side in [Side::White, Side::Black] {
            if self.count_kind(side, PieceKind::Pawn) > 8 {
                return Err("position contains more than eight pawns for one side".into());
            }
            let pieces = self
                .board
                .iter()
                .flatten()
                .filter(|piece| piece.side == side)
                .count();
            if pieces > 16 {
                return Err("position contains more than sixteen pieces for one side".into());
            }
            // Even with all eight pawns promoted, material cannot exceed one
            // original queen plus eight promoted queens, or two original
            // rooks/bishops/knights plus eight promoted pieces of that kind.
            let mut minimum_promotions = 0usize;
            for (kind, original, maximum, name) in [
                (PieceKind::Queen, 1, 9, "queens"),
                (PieceKind::Rook, 2, 10, "rooks"),
                (PieceKind::Bishop, 2, 10, "bishops"),
                (PieceKind::Knight, 2, 10, "knights"),
            ] {
                let count = self.count_kind(side, kind);
                if count > maximum {
                    return Err(format!(
                        "position contains an impossible number of {} for one side",
                        name
                    ));
                }
                minimum_promotions += count.saturating_sub(original);
            }
            // A promoted pawn is no longer a pawn. Excess queens/rooks/
            // bishops/knights therefore consume part of the eight-pawn
            // allotment; counting each piece kind independently would miss
            // positions such as eight pawns plus a second queen.
            if self.count_kind(side, PieceKind::Pawn) + minimum_promotions > 8 {
                return Err(
                    "position contains impossible pawn/promotion material for one side".into(),
                );
            }
        }
        // The side that is not to move cannot already be in check: that would
        // mean the preceding move left its own king en prise.
        if self.in_check(self.turn.opposite()) {
            return Err("impossible position: the side not to move is in check".into());
        }
        Ok(())
    }

    fn validate_castling_rights(&self) -> Result<(), String> {
        for (rights, side, home_rank, king_file) in [
            (WHITE_KINGSIDE | WHITE_QUEENSIDE, Side::White, 0, 4),
            (BLACK_KINGSIDE | BLACK_QUEENSIDE, Side::Black, 7, 4),
        ] {
            if self.castling & rights == 0 {
                continue;
            }
            if self.board[idx(king_file, home_rank)]
                != Some(Piece {
                    side,
                    kind: PieceKind::King,
                })
            {
                return Err(
                    "FEN castling right is present without the king on its initial square".into(),
                );
            }
        }
        for (right, side, home_rank, rook_file) in [
            (WHITE_KINGSIDE, Side::White, 0, 7),
            (WHITE_QUEENSIDE, Side::White, 0, 0),
            (BLACK_KINGSIDE, Side::Black, 7, 7),
            (BLACK_QUEENSIDE, Side::Black, 7, 0),
        ] {
            if self.castling & right != 0
                && self.board[idx(rook_file, home_rank)]
                    != Some(Piece {
                        side,
                        kind: PieceKind::Rook,
                    })
            {
                return Err("FEN castling right is present without the corresponding rook".into());
            }
        }
        Ok(())
    }

    fn validate_en_passant(&self) -> Result<(), String> {
        let Some(ep_square) = self.ep else {
            return Ok(());
        };
        let ep_file = file(ep_square);
        let (pawn_rank, start_rank) = if self.turn == Side::White {
            // Black has just advanced two squares; the black pawn is on rank
            // five (index 4), the ep square is on rank six (index 5), and the
            // origin square on rank seven must now be empty.
            (4usize, 6usize)
        } else {
            (3usize, 1usize)
        };
        let pawn_side = self.turn.opposite();
        if self.board[ep_square].is_some() || self.board[idx(ep_file, start_rank)].is_some() {
            return Err("FEN en-passant square or pawn-origin square is occupied".into());
        }
        if self.board[idx(ep_file, pawn_rank)]
            != Some(Piece {
                side: pawn_side,
                kind: PieceKind::Pawn,
            })
        {
            return Err("FEN en-passant square has no corresponding double-moved pawn".into());
        }
        Ok(())
    }

    fn count_kind(&self, side: Side, kind: PieceKind) -> usize {
        self.board
            .iter()
            .flatten()
            .filter(|piece| piece.side == side && piece.kind == kind)
            .count()
    }

    fn king_square(&self, side: Side) -> Option<usize> {
        self.board.iter().position(|piece| {
            piece.is_some_and(|piece| piece.side == side && piece.kind == PieceKind::King)
        })
    }

    pub fn in_check(&self, side: Side) -> bool {
        self.king_square(side)
            .is_some_and(|king| self.is_attacked(king, side.opposite()))
    }

    fn piece_at(&self, square: usize) -> Option<Piece> {
        self.board[square]
    }

    fn is_attacked(&self, target: usize, by: Side) -> bool {
        let tf = file(target) as isize;
        let tr = rank(target) as isize;

        // Pawns. A white pawn attacking target sits one rank below it; a
        // black pawn sits one rank above it.
        let pawn_rank = if by == Side::White { tr - 1 } else { tr + 1 };
        for pawn_file in [tf - 1, tf + 1] {
            if on_board(pawn_file, pawn_rank)
                && self.piece_at(idx(pawn_file as usize, pawn_rank as usize))
                    == Some(Piece {
                        side: by,
                        kind: PieceKind::Pawn,
                    })
            {
                return true;
            }
        }

        for (df, dr) in [
            (1, 2),
            (2, 1),
            (2, -1),
            (1, -2),
            (-1, -2),
            (-2, -1),
            (-2, 1),
            (-1, 2),
        ] {
            let f = tf + df;
            let r = tr + dr;
            if on_board(f, r)
                && self.piece_at(idx(f as usize, r as usize))
                    == Some(Piece {
                        side: by,
                        kind: PieceKind::Knight,
                    })
            {
                return true;
            }
        }

        for (df, dr) in [
            (1, 1),
            (1, -1),
            (-1, 1),
            (-1, -1),
            (1, 0),
            (-1, 0),
            (0, 1),
            (0, -1),
        ] {
            let f = tf + df;
            let r = tr + dr;
            if on_board(f, r)
                && self.piece_at(idx(f as usize, r as usize))
                    == Some(Piece {
                        side: by,
                        kind: PieceKind::King,
                    })
            {
                return true;
            }
        }

        let sliding = [
            ((1, 1), true),
            ((1, -1), true),
            ((-1, 1), true),
            ((-1, -1), true),
            ((1, 0), false),
            ((-1, 0), false),
            ((0, 1), false),
            ((0, -1), false),
        ];
        for ((df, dr), diagonal) in sliding {
            let mut f = tf + df;
            let mut r = tr + dr;
            while on_board(f, r) {
                if let Some(piece) = self.piece_at(idx(f as usize, r as usize)) {
                    if piece.side == by {
                        let attacks = if diagonal {
                            piece.kind == PieceKind::Bishop || piece.kind == PieceKind::Queen
                        } else {
                            piece.kind == PieceKind::Rook || piece.kind == PieceKind::Queen
                        };
                        if attacks {
                            return true;
                        }
                    }
                    break;
                }
                f += df;
                r += dr;
            }
        }
        false
    }

    pub fn legal_moves(&self) -> Vec<ChessMove> {
        self.pseudo_moves()
            .into_iter()
            .filter(|mv| {
                let next = self.apply(*mv);
                !next.in_check(self.turn)
            })
            .collect()
    }

    fn push_pawn_move(
        moves: &mut Vec<ChessMove>,
        from: usize,
        to: usize,
        promotion_rank: usize,
        en_passant: bool,
    ) {
        if rank(to) == promotion_rank {
            for promotion in [
                PieceKind::Queen,
                PieceKind::Rook,
                PieceKind::Bishop,
                PieceKind::Knight,
            ] {
                moves.push(ChessMove {
                    from,
                    to,
                    promotion: Some(promotion),
                    en_passant,
                    castle: false,
                });
            }
        } else {
            moves.push(ChessMove {
                from,
                to,
                promotion: None,
                en_passant,
                castle: false,
            });
        }
    }

    fn pseudo_moves(&self) -> Vec<ChessMove> {
        let mut moves = Vec::new();
        for (from, piece) in self
            .board
            .iter()
            .enumerate()
            .filter_map(|(sq, p)| p.map(|p| (sq, p)))
        {
            if piece.side != self.turn {
                continue;
            }
            let f = file(from) as isize;
            let r = rank(from) as isize;
            match piece.kind {
                PieceKind::Pawn => {
                    let direction = if piece.side == Side::White { 1 } else { -1 };
                    let start_rank = if piece.side == Side::White { 1 } else { 6 };
                    let promotion_rank = if piece.side == Side::White { 7 } else { 0 };
                    let one_rank = r + direction;
                    if on_board(f, one_rank) {
                        let one = idx(f as usize, one_rank as usize);
                        if self.board[one].is_none() {
                            Self::push_pawn_move(&mut moves, from, one, promotion_rank, false);
                            let two_rank = r + 2 * direction;
                            if rank(from) == start_rank && on_board(f, two_rank) {
                                let two = idx(f as usize, two_rank as usize);
                                if self.board[two].is_none() {
                                    moves.push(ChessMove {
                                        from,
                                        to: two,
                                        promotion: None,
                                        en_passant: false,
                                        castle: false,
                                    });
                                }
                            }
                        }
                    }
                    for df in [-1, 1] {
                        let cf = f + df;
                        let cr = r + direction;
                        if !on_board(cf, cr) {
                            continue;
                        }
                        let to = idx(cf as usize, cr as usize);
                        let capture =
                            self.board[to].is_some_and(|target| target.side != piece.side);
                        let ep = self.ep == Some(to) && self.board[to].is_none();
                        if capture || ep {
                            Self::push_pawn_move(&mut moves, from, to, promotion_rank, ep);
                        }
                    }
                }
                PieceKind::Knight => {
                    for (df, dr) in [
                        (1, 2),
                        (2, 1),
                        (2, -1),
                        (1, -2),
                        (-1, -2),
                        (-2, -1),
                        (-2, 1),
                        (-1, 2),
                    ] {
                        self.push_step_move(&mut moves, from, f + df, r + dr, piece.side);
                    }
                }
                PieceKind::Bishop => {
                    self.push_sliding_moves(&mut moves, from, piece.side, true, false)
                }
                PieceKind::Rook => {
                    self.push_sliding_moves(&mut moves, from, piece.side, false, true)
                }
                PieceKind::Queen => {
                    self.push_sliding_moves(&mut moves, from, piece.side, true, true)
                }
                PieceKind::King => {
                    for df in -1..=1 {
                        for dr in -1..=1 {
                            if df != 0 || dr != 0 {
                                self.push_step_move(&mut moves, from, f + df, r + dr, piece.side);
                            }
                        }
                    }
                    self.push_castles(&mut moves, piece.side);
                }
            }
        }
        moves
    }

    fn push_step_move(
        &self,
        moves: &mut Vec<ChessMove>,
        from: usize,
        file: isize,
        rank: isize,
        side: Side,
    ) {
        if !on_board(file, rank) {
            return;
        }
        let to = idx(file as usize, rank as usize);
        if self.board[to].is_none_or(|target| target.side != side) {
            moves.push(ChessMove {
                from,
                to,
                promotion: None,
                en_passant: false,
                castle: false,
            });
        }
    }

    fn push_sliding_moves(
        &self,
        moves: &mut Vec<ChessMove>,
        from: usize,
        side: Side,
        diagonal: bool,
        orthogonal: bool,
    ) {
        let mut directions = Vec::new();
        if diagonal {
            directions.extend([(1, 1), (1, -1), (-1, 1), (-1, -1)]);
        }
        if orthogonal {
            directions.extend([(1, 0), (-1, 0), (0, 1), (0, -1)]);
        }
        for (df, dr) in directions {
            let mut f = file(from) as isize + df;
            let mut r = rank(from) as isize + dr;
            while on_board(f, r) {
                let to = idx(f as usize, r as usize);
                match self.board[to] {
                    None => moves.push(ChessMove {
                        from,
                        to,
                        promotion: None,
                        en_passant: false,
                        castle: false,
                    }),
                    Some(target) => {
                        if target.side != side {
                            moves.push(ChessMove {
                                from,
                                to,
                                promotion: None,
                                en_passant: false,
                                castle: false,
                            });
                        }
                        break;
                    }
                }
                f += df;
                r += dr;
            }
        }
    }

    fn push_castles(&self, moves: &mut Vec<ChessMove>, side: Side) {
        let (home_rank, kingside, queenside) = if side == Side::White {
            (0, WHITE_KINGSIDE, WHITE_QUEENSIDE)
        } else {
            (7, BLACK_KINGSIDE, BLACK_QUEENSIDE)
        };
        let king_from = idx(4, home_rank);
        if self.board[king_from]
            != Some(Piece {
                side,
                kind: PieceKind::King,
            })
            || self.in_check(side)
        {
            return;
        }
        let rook = |file_index| {
            self.board[idx(file_index, home_rank)]
                == Some(Piece {
                    side,
                    kind: PieceKind::Rook,
                })
        };
        if self.castling & kingside != 0
            && rook(7)
            && self.board[idx(5, home_rank)].is_none()
            && self.board[idx(6, home_rank)].is_none()
            && !self.is_attacked(idx(5, home_rank), side.opposite())
            && !self.is_attacked(idx(6, home_rank), side.opposite())
        {
            moves.push(ChessMove {
                from: king_from,
                to: idx(6, home_rank),
                promotion: None,
                en_passant: false,
                castle: true,
            });
        }
        if self.castling & queenside != 0
            && rook(0)
            && self.board[idx(1, home_rank)].is_none()
            && self.board[idx(2, home_rank)].is_none()
            && self.board[idx(3, home_rank)].is_none()
            && !self.is_attacked(idx(3, home_rank), side.opposite())
            && !self.is_attacked(idx(2, home_rank), side.opposite())
        {
            moves.push(ChessMove {
                from: king_from,
                to: idx(2, home_rank),
                promotion: None,
                en_passant: false,
                castle: true,
            });
        }
    }

    pub fn apply(&self, mv: ChessMove) -> Self {
        let mut next = self.clone();
        let Some(mut piece) = next.board[mv.from].take() else {
            return next;
        };
        if mv.en_passant {
            let captured = if piece.side == Side::White {
                mv.to.saturating_sub(8)
            } else {
                mv.to + 8
            };
            if captured < 64 {
                next.board[captured] = None;
            }
        }
        if mv.castle {
            let home_rank = rank(mv.from);
            if file(mv.to) == 6 {
                next.board[idx(5, home_rank)] = next.board[idx(7, home_rank)].take();
            } else {
                next.board[idx(3, home_rank)] = next.board[idx(0, home_rank)].take();
            }
        }
        if let Some(promotion) = mv.promotion {
            piece.kind = promotion;
        }
        next.board[mv.to] = Some(piece);

        if piece.kind == PieceKind::King {
            match piece.side {
                Side::White => next.castling &= !(WHITE_KINGSIDE | WHITE_QUEENSIDE),
                Side::Black => next.castling &= !(BLACK_KINGSIDE | BLACK_QUEENSIDE),
            }
        }
        for (square, rights) in [
            (idx(0, 0), WHITE_QUEENSIDE),
            (idx(7, 0), WHITE_KINGSIDE),
            (idx(0, 7), BLACK_QUEENSIDE),
            (idx(7, 7), BLACK_KINGSIDE),
        ] {
            if mv.from == square || mv.to == square {
                next.castling &= !rights;
            }
        }

        next.ep = None;
        if piece.kind == PieceKind::Pawn && rank(mv.from).abs_diff(rank(mv.to)) == 2 {
            next.ep = Some((mv.from + mv.to) / 2);
        }
        if self.turn == Side::Black {
            next.fullmove = next.fullmove.saturating_add(1);
        }
        next.turn = self.turn.opposite();
        next
    }

    pub fn terminal_suffix(&self) -> Option<CheckSuffix> {
        if !self.legal_moves().is_empty() {
            return None;
        }
        if self.in_check(self.turn) {
            Some(CheckSuffix::Mate)
        } else {
            None
        }
    }

    pub fn is_stalemate(&self) -> bool {
        self.legal_moves().is_empty() && !self.in_check(self.turn)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CastleSide {
    King,
    Queen,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ParsedSan {
    pub original: String,
    pub kind: PieceKind,
    pub source_file: Option<usize>,
    pub source_rank: Option<usize>,
    pub capture: bool,
    pub to: Option<usize>,
    pub promotion: Option<PieceKind>,
    pub castle: Option<CastleSide>,
    pub suffix: Option<CheckSuffix>,
    pub annotation: String,
    pub zero_castle: bool,
}

impl ParsedSan {
    pub fn parse(input: &str) -> Result<Self, String> {
        let original = input.trim().to_string();
        if original.is_empty() {
            return Err("empty SAN token".into());
        }
        let mut body = original.as_str();
        let annotation_start = body
            .char_indices()
            .rev()
            .find_map(|(index, ch)| {
                (!matches!(ch, '!' | '?' | '‼' | '⁇' | '⁉' | '⁈')).then_some(index + ch.len_utf8())
            })
            .unwrap_or(0);
        let annotation = body[annotation_start..].to_string();
        body = &body[..annotation_start];
        if body.is_empty() {
            return Err("SAN token contains only annotation suffixes".into());
        }
        let suffix = if let Some(stripped) = body.strip_suffix('+') {
            body = stripped;
            Some(CheckSuffix::Check)
        } else if let Some(stripped) = body.strip_suffix('#') {
            body = stripped;
            Some(CheckSuffix::Mate)
        } else {
            None
        };
        if body.ends_with('+') || body.ends_with('#') {
            return Err("multiple check/checkmate suffixes are not valid SAN".into());
        }

        let zero_castle = body.starts_with('0');
        let castle = match body {
            "O-O" | "0-0" => Some(CastleSide::King),
            "O-O-O" | "0-0-0" => Some(CastleSide::Queen),
            _ => None,
        };
        if let Some(castle) = castle {
            return Ok(Self {
                original,
                kind: PieceKind::King,
                source_file: None,
                source_rank: None,
                capture: false,
                to: None,
                promotion: None,
                castle: Some(castle),
                suffix,
                annotation,
                zero_castle,
            });
        }

        let mut main = body;
        let mut promotion = None;
        if let Some(eq) = main.rfind('=') {
            let letter = main[eq + 1..].chars().next().unwrap_or(' ');
            if main[eq + 1..].len() != 1 {
                return Err("promotion piece must be a single letter".into());
            }
            promotion = Some(match letter {
                'Q' => PieceKind::Queen,
                'R' => PieceKind::Rook,
                'B' => PieceKind::Bishop,
                'N' => PieceKind::Knight,
                _ => return Err(format!("invalid promotion piece '{}'", letter)),
            });
            main = &main[..eq];
        }
        if !main.is_ascii() {
            return Err("SAN chess notation must use ASCII characters".into());
        }
        let bytes = main.as_bytes();
        if bytes.len() < 2 {
            return Err("SAN token is missing a destination square".into());
        }
        let dest_file = bytes[bytes.len() - 2];
        let dest_rank = bytes[bytes.len() - 1];
        if !(b'a'..=b'h').contains(&dest_file) || !(b'1'..=b'8').contains(&dest_rank) {
            return Err("SAN destination must be a square from a1 to h8".into());
        }
        let to = idx((dest_file - b'a') as usize, (dest_rank - b'1') as usize);
        let mut prefix = &main[..bytes.len() - 2];
        let mut kind = PieceKind::Pawn;
        if let Some(first) = prefix.chars().next() {
            if matches!(first, 'K' | 'Q' | 'R' | 'B' | 'N') {
                kind = match first {
                    'K' => PieceKind::King,
                    'Q' => PieceKind::Queen,
                    'R' => PieceKind::Rook,
                    'B' => PieceKind::Bishop,
                    'N' => PieceKind::Knight,
                    _ => unreachable!(),
                };
                prefix = &prefix[1..];
            }
        }
        let capture = prefix.ends_with('x');
        if capture {
            prefix = &prefix[..prefix.len() - 1];
        }
        if prefix.contains('x') {
            return Err("SAN capture marker is in an invalid position".into());
        }
        if prefix.len() > 2 {
            return Err("too much SAN disambiguation".into());
        }
        let mut source_file = None;
        let mut source_rank = None;
        for ch in prefix.chars() {
            if ('a'..='h').contains(&ch) {
                if source_file.is_some() {
                    return Err("duplicate SAN file disambiguation".into());
                }
                source_file = Some((ch as u8 - b'a') as usize);
            } else if ('1'..='8').contains(&ch) {
                if source_rank.is_some() {
                    return Err("duplicate SAN rank disambiguation".into());
                }
                source_rank = Some((ch as u8 - b'1') as usize);
            } else {
                return Err(format!("invalid SAN disambiguation character '{}'", ch));
            }
        }
        if prefix.len() == 2 {
            if source_file.is_none() || source_rank.is_none() {
                return Err("two-character SAN disambiguation must contain a file and rank".into());
            }
            let mut chars = prefix.chars();
            if !chars.next().is_some_and(|ch| ('a'..='h').contains(&ch)) {
                return Err("SAN disambiguation must use file before rank".into());
            }
        }
        if kind == PieceKind::Pawn && source_rank.is_some() {
            return Err("pawn SAN may use file but not rank disambiguation".into());
        }
        if kind == PieceKind::Pawn && capture && source_file.is_none() {
            return Err("pawn capture SAN must identify the source file".into());
        }
        if kind == PieceKind::Pawn && !capture && source_file.is_some() {
            return Err("non-capturing pawn SAN must not contain file disambiguation".into());
        }
        if kind != PieceKind::Pawn && promotion.is_some() {
            return Err("only pawn moves may contain a promotion piece".into());
        }
        Ok(Self {
            original,
            kind,
            source_file,
            source_rank,
            capture,
            to: Some(to),
            promotion,
            castle: None,
            suffix,
            annotation,
            zero_castle,
        })
    }

    pub fn annotation_valid(&self) -> bool {
        self.annotation.is_empty()
            || matches!(
                self.annotation.as_str(),
                "!" | "?" | "!!" | "??" | "!?" | "?!"
            )
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SanResolutionError {
    NoLegalMove,
    Ambiguous,
}

fn is_capture(position: &Position, mv: ChessMove) -> bool {
    mv.en_passant || position.board[mv.to].is_some()
}

pub fn resolve_san(position: &Position, san: &ParsedSan) -> Result<ChessMove, SanResolutionError> {
    let legal = position.legal_moves();
    let candidates: Vec<ChessMove> = legal
        .into_iter()
        .filter(|mv| {
            if let Some(castle) = san.castle {
                return mv.castle
                    && file(mv.to)
                        == match castle {
                            CastleSide::King => 6,
                            CastleSide::Queen => 2,
                        };
            }
            let Some(piece) = position.board[mv.from] else {
                return false;
            };
            piece.kind == san.kind
                && Some(mv.to) == san.to
                && san.source_file.is_none_or(|f| file(mv.from) == f)
                && san.source_rank.is_none_or(|r| rank(mv.from) == r)
                && san.promotion == mv.promotion
                && san.capture == is_capture(position, *mv)
        })
        .collect();
    match candidates.len() {
        0 => Err(SanResolutionError::NoLegalMove),
        1 => Ok(candidates[0]),
        _ => Err(SanResolutionError::Ambiguous),
    }
}

/// Determine the minimum SAN piece disambiguation required for a legal move.
/// Pawn capture files are handled separately by the SAN parser because they
/// are part of ordinary pawn capture notation rather than piece disambiguation.
pub fn required_san_disambiguation(position: &Position, mv: ChessMove) -> (bool, bool) {
    let Some(piece) = position.board[mv.from] else {
        return (false, false);
    };
    if piece.kind == PieceKind::Pawn || mv.castle {
        return (false, false);
    }
    let competitors: Vec<ChessMove> = position
        .legal_moves()
        .into_iter()
        .filter(|candidate| {
            candidate.from != mv.from
                && candidate.to == mv.to
                && candidate.promotion == mv.promotion
                && position.board[candidate.from]
                    .is_some_and(|other| other.side == piece.side && other.kind == piece.kind)
        })
        .collect();
    if competitors.is_empty() {
        return (false, false);
    }
    if competitors
        .iter()
        .all(|candidate| file(candidate.from) != file(mv.from))
    {
        return (true, false);
    }
    if competitors
        .iter()
        .all(|candidate| rank(candidate.from) != rank(mv.from))
    {
        return (false, true);
    }
    (true, true)
}

pub fn suffix_after_move(position: &Position, mv: ChessMove) -> (Position, Option<CheckSuffix>) {
    let next = position.apply(mv);
    let suffix = if next.in_check(next.turn) {
        if next.legal_moves().is_empty() {
            Some(CheckSuffix::Mate)
        } else {
            Some(CheckSuffix::Check)
        }
    } else {
        None
    };
    (next, suffix)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn play(position: &Position, san_text: &str) -> Position {
        let san = ParsedSan::parse(san_text).unwrap();
        let mv = resolve_san(position, &san).unwrap();
        position.apply(mv)
    }

    #[test]
    fn validates_basic_legal_moves_and_castling() {
        let mut pos = Position::initial();
        pos = play(&pos, "e4");
        pos = play(&pos, "e5");
        pos = play(&pos, "Nf3");
        pos = play(&pos, "Nc6");
        pos = play(&pos, "Bc4");
        pos = play(&pos, "Bc5");
        assert!(pos
            .legal_moves()
            .iter()
            .any(|mv| mv.castle && file(mv.to) == 6));
    }

    #[test]
    fn detects_illegal_and_ambiguous_san() {
        let pos = Position::initial();
        let impossible = ParsedSan::parse("e5").unwrap();
        assert_eq!(
            resolve_san(&pos, &impossible),
            Err(SanResolutionError::NoLegalMove)
        );
        let after_c3 = play(&Position::initial(), "c3");
        let ambiguous = ParsedSan::parse("Nd2").unwrap();
        // Only one knight can reach d2 in the initial position. Use a custom
        // position with knights on f2 and b1 both able to reach d2.
        let custom =
            Position::from_fen("rnbqkbnr/pppppppp/8/8/8/5N2/PPP1PPPP/RNBQKB1R w KQkq - 0 1")
                .unwrap();
        assert_eq!(
            resolve_san(&custom, &ambiguous),
            Err(SanResolutionError::Ambiguous)
        );
        let _ = after_c3;
    }

    #[test]
    fn malformed_unicode_san_is_an_error_not_a_panic() {
        assert!(ParsedSan::parse("€a3").is_err());
        assert!(ParsedSan::parse("N€a3").is_err());
    }

    #[test]
    fn validates_en_passant_and_promotion() {
        let pos = Position::from_fen("4k3/8/8/3pP3/8/8/8/4K3 w - d6 0 1").unwrap();
        let san = ParsedSan::parse("exd6").unwrap();
        let mv = resolve_san(&pos, &san).unwrap();
        assert!(mv.en_passant);
        let promotion_pos = Position::from_fen("4k3/P7/8/8/8/8/8/4K3 w - - 0 1").unwrap();
        let promotion = ParsedSan::parse("a8=Q").unwrap();
        assert!(resolve_san(&promotion_pos, &promotion).is_ok());
    }

    fn perft(position: &Position, depth: usize) -> u64 {
        if depth == 0 {
            return 1;
        }
        position
            .legal_moves()
            .iter()
            .map(|mv| perft(&position.apply(*mv), depth - 1))
            .sum()
    }

    #[test]
    fn legal_move_generation_matches_standard_perft_positions() {
        let initial = Position::initial();
        assert_eq!(perft(&initial, 1), 20);
        assert_eq!(perft(&initial, 2), 400);
        assert_eq!(perft(&initial, 3), 8902);

        // Kiwipete exercises castling, pins, promotions, and complex sliding
        // piece interaction. The first two node counts are standard knowns.
        let kiwipete = Position::from_fen(
            "r3k2r/p1ppqpb1/bn2pnp1/3PN3/1p2P3/2N2Q1p/PPPBBPPP/R3K2R w KQkq - 0 1",
        )
        .unwrap();
        assert_eq!(perft(&kiwipete, 1), 48);
        assert_eq!(perft(&kiwipete, 2), 2039);
        assert_eq!(perft(&kiwipete, 3), 97862);

        // CPW position 3 exercises en-passant capture legality, pinned
        // pieces, and edge-of-board king movement.
        let pins_ep = Position::from_fen("8/2p5/3p4/KP5r/1R3p1k/8/4P1P1/8 w - - 0 1").unwrap();
        assert_eq!(perft(&pins_ep, 1), 14);
        assert_eq!(perft(&pins_ep, 2), 191);
        assert_eq!(perft(&pins_ep, 3), 2812);

        // CPW position 4 exercises underpromotions, castling constraints,
        // captures to the back rank, and complex king safety.
        let promotions =
            Position::from_fen("r3k2r/Pppp1ppp/1b3nbN/nP6/BBP1P3/q4N2/Pp1P2PP/R2Q1RK1 w kq - 0 1")
                .unwrap();
        assert_eq!(perft(&promotions, 1), 6);
        assert_eq!(perft(&promotions, 2), 264);
        assert_eq!(perft(&promotions, 3), 9467);
    }

    #[test]
    fn recognizes_checkmate_and_stalemate() {
        let mate =
            Position::from_fen("rnb1kbnr/pppp1ppp/8/4p3/6Pq/5P2/PPPPP2P/RNBQKBNR w KQkq - 1 3")
                .unwrap();
        assert_eq!(mate.terminal_suffix(), Some(CheckSuffix::Mate));
        let stalemate = Position::from_fen("7k/5Q2/6K1/8/8/8/8/8 b - - 0 1").unwrap();
        assert!(stalemate.is_stalemate());
    }
}
