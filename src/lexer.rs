use crate::error::{ErrorForja, ErrorTipo, Span};
use crate::token::{Token, TokenTipo};

/// Tokenizador/Lexer para el lenguaje Forja (fa)
///
/// Un `string_buf` reutilizable evita crear/destruir Strings temporales en
/// cada llamada a `leer_identificador_o_keyword()` y `leer_numero()`.
pub struct Lexer {
    fuente: Vec<char>,
    pos: usize,
    linea: usize,
    columna: usize,
    /// Buffer de tokens pendientes para interpolación de strings
    tokens_pendientes: Vec<Token>,
    /// Buffer reutilizable para construir strings de tokens (evita allocations
    /// repetidas de String en hot paths como identificadores y números)
    buffer_texto: String,
}

impl Lexer {
    pub fn new(fuente: &str) -> Self {
        // Pre-reservar capacidad para tokens basado en la longitud del fuente
        // (heurística: ~1 token cada 5 caracteres como mínimo)
        let estimated_tokens = (fuente.len() / 5).max(64);
        Lexer {
            fuente: fuente.chars().collect(),
            pos: 0,
            linea: 1,
            columna: 1,
            tokens_pendientes: Vec::with_capacity(estimated_tokens / 4),
            buffer_texto: String::with_capacity(64),
        }
    }

    /// Procesa todo el código fuente y devuelve un Vec de Tokens
    pub fn tokenize(&mut self) -> Result<Vec<Token>, Vec<ErrorForja>> {
        // Pre-asignar capacidad para reducir reallocs (estimación: 1 token cada 5 chars)
        let estimated = (self.fuente.len() / 5).max(64);
        let mut tokens = Vec::with_capacity(estimated);
        let mut errores = Vec::with_capacity(4);

        loop {
            self.skip_whitespace();
            self.skip_comentarios();

            // Los tokens pendientes de una interpolación (${...}) se encolan
            // aunque el fuente ya haya llegado al final; drenarlos antes del EOF.
            if self.pos >= self.fuente.len() && self.tokens_pendientes.is_empty() {
                tokens.push(Token::nuevo(TokenTipo::EOF, self.linea, self.columna));
                break;
            }

            let inicio = self.pos;
            let pendientes_antes = self.tokens_pendientes.len();
            match self.next_token() {
                Ok(Some(mut token)) => {
                    // Los tokens encolados por interpolación ya no están en
                    // `pos`; solo se marca el span del token escaneado ahora.
                    if token.span.is_none() && pendientes_antes == 0 {
                        token.span = Some(forja_span::Span::nuevo(
                            forja_span::ArchivoId::default(),
                            inicio,
                            self.pos,
                        ));
                    }
                    tokens.push(token);
                }
                Ok(None) => break,
                Err(err) => errores.push(err),
            }
        }

        if errores.is_empty() {
            Ok(tokens)
        } else {
            Err(errores)
        }
    }

    /// Obtiene el siguiente token sin consumirlo (lookahead)
    #[allow(dead_code)]
    pub fn peek(&self) -> Option<char> {
        self.fuente.get(self.pos).copied()
    }

    /// Consume el siguiente caracter
    fn advance(&mut self) -> Option<char> {
        let ch = self.fuente.get(self.pos).copied()?;
        self.pos += 1;
        if ch == '\n' {
            self.linea += 1;
            self.columna = 1;
        } else {
            self.columna += 1;
        }
        Some(ch)
    }

    /// Mira el caracter actual sin consumirlo
    fn actual(&self) -> Option<char> {
        self.fuente.get(self.pos).copied()
    }

    /// Omite espacios en blanco
    fn skip_whitespace(&mut self) {
        while let Some(ch) = self.actual() {
            if ch == ' ' || ch == '\t' || ch == '\n' || ch == '\r' {
                self.advance();
            } else {
                break;
            }
        }
    }

    /// Omite comentarios de línea (//) y bloque (/* */)
    /// NOTA: No omite /// (doc comments), los deja para next_token()
    fn skip_comentarios(&mut self) {
        loop {
            if self.actual() == Some('/') {
                let next = self.fuente.get(self.pos + 1).copied();
                if next == Some('/') {
                    // Si es /// (tres barras), es un doc comment — no omitir
                    if self.fuente.get(self.pos + 2).copied() == Some('/') {
                        break;
                    }
                    // Comentario de línea: skip hasta \n o EOF
                    while let Some(ch) = self.actual() {
                        if ch == '\n' {
                            break;
                        }
                        self.advance();
                    }
                    self.skip_whitespace();
                } else if next == Some('*') {
                    // Comentario de bloque: skip hasta */
                    self.advance(); // skip /
                    self.advance(); // skip *
                    loop {
                        match self.advance() {
                            Some('*') if self.actual() == Some('/') => {
                                self.advance(); // skip /
                                break;
                            }
                            Some(_) => continue,
                            None => break, // EOF sin cerrar comentario
                        }
                    }
                    self.skip_whitespace();
                } else {
                    break;
                }
            } else {
                break;
            }
        }
    }

    /// Identifica si una palabra es keyword o identificador
    fn identificar_keyword(&self, palabra: &str) -> TokenTipo {
        match palabra {
            "no" => TokenTipo::No,
            "variable" | "var" => TokenTipo::Variable,
            "constante" | "const" => TokenTipo::Constante,
            "mut" => TokenTipo::Mut,
            "si" => TokenTipo::Si,
            "sino" => TokenTipo::Sino,
            // `y`/`o` NO son keywords: el parser los reconoce como operador
            // lógico solo en posición de operador, así siguen sirviendo como
            // nombre de variable (`variable y = 2`).
            "mientras" => TokenTipo::Mientras,
            "para" => TokenTipo::Para,
            "repetir" => TokenTipo::Repetir,
            "romper" | "break" => TokenTipo::Romper,
            "continuar" | "continue" => TokenTipo::Continuar,
            "clase" => TokenTipo::Clase,
            "constructor" => TokenTipo::Constructor,
            "este" => TokenTipo::Este,
            "nuevo" => TokenTipo::Nuevo,
            "funcion" | "fun" | "func" => TokenTipo::Funcion,
            "prestado" => TokenTipo::Prestado,
            "escribir" => TokenTipo::Escribir,
            "leer" => TokenTipo::Leer,
            "BD" => TokenTipo::BD,
            "verdadero" => TokenTipo::Verdadero,
            "falso" => TokenTipo::Falso,
            "nulo" => TokenTipo::Nulo,
            "retornar" => TokenTipo::Retornar,
            "externo" | "externa" => TokenTipo::Externo,
            "importar" => TokenTipo::Importar,
            "tipo" => TokenTipo::Tipo,
            "coincidir" => TokenTipo::Coincidir,
            "caso" => TokenTipo::Caso,

            "hilo" => TokenTipo::Hilo,
            "canal" => TokenTipo::Canal,
            "enviar" => TokenTipo::Enviar,
            "recibir" => TokenTipo::Recibir,
            "unir" => TokenTipo::Unir,
            "rasgo" => TokenTipo::Rasgo,
            "implementa" => TokenTipo::Implementa,
            "donde" => TokenTipo::Donde,
            "seleccionar" => TokenTipo::Seleccionar,
            "tiempo" => TokenTipo::Tiempo,
            "otro" => TokenTipo::Otro,
            "asincrona" => TokenTipo::Asincrona,
            "await" => TokenTipo::Await,
            "cuando" => TokenTipo::Cuando,
            // Contratos Design by Contract
            "requiere" => TokenTipo::Requiere,
            "asegura" => TokenTipo::Asegura,
            "siempre" => TokenTipo::Siempre,
            "resultado" => TokenTipo::ResultadoKw,
            "anterior" => TokenTipo::Anterior,
            // Tipos de datos como soft keywords: son keywords solo en contexto de tipos,
            // pero identificadores normales en otros contextos (expresiones, etc.)
            // Entero, Decimal, Texto, Booleano → se devuelven como Identificador
            // para que parse_tipo() los maneje por nombre en el parser.
            "Texto" => TokenTipo::Identificador("Texto".to_string()),
            "Entero" => TokenTipo::Identificador("Entero".to_string()),
            "Decimal" => TokenTipo::Identificador("Decimal".to_string()),
            "Booleano" => TokenTipo::Identificador("Booleano".to_string()),
            "Exacto" => TokenTipo::Identificador("Exacto".to_string()),
            _ => TokenTipo::Identificador(palabra.to_string()),
        }
    }

    /// Lee un identificador o keyword
    fn leer_identificador_o_keyword(&mut self) -> TokenTipo {
        // Reutilizar string_buf en vez de crear un String new por cada token
        self.buffer_texto.clear();
        while let Some(ch) = self.actual() {
            if ch.is_alphanumeric() || ch == '_' {
                self.buffer_texto.push(ch);
                self.advance();
            } else {
                break;
            }
        }
        self.identificar_keyword(&self.buffer_texto)
    }

    /// Lee un número (entero, decimal o exacto)
    fn leer_numero(&mut self) -> TokenTipo {
        // Reutilizar string_buf para la parte entera
        self.buffer_texto.clear();
        while let Some(ch) = self.actual() {
            if ch.is_ascii_digit() {
                self.buffer_texto.push(ch);
                self.advance();
            } else {
                break;
            }
        }
        let parte_entera = self.buffer_texto.clone();

        let mut parte_fraccion = String::new();
        let mut tiene_punto = false;

        // Verificar si tiene punto decimal
        if self.actual() == Some('.') {
            let next = self.fuente.get(self.pos + 1).copied();
            if next.is_some() && next.unwrap().is_ascii_digit() {
                tiene_punto = true;
                self.advance(); // consume .
                while let Some(ch) = self.actual() {
                    if ch.is_ascii_digit() {
                        parte_fraccion.push(ch);
                        self.advance();
                    } else {
                        break;
                    }
                }
            }
        }

        // Verificar si tiene exponente (e/E)
        if self.actual() == Some('e') || self.actual() == Some('E') {
            self.advance(); // consume e/E
            let mut exp_texto = String::new();
            // Signo opcional
            if self.actual() == Some('+') || self.actual() == Some('-') {
                exp_texto.push(self.actual().unwrap());
                self.advance();
            }
            // Leer dígitos del exponente
            while let Some(ch) = self.actual() {
                if ch.is_ascii_digit() {
                    exp_texto.push(ch);
                    self.advance();
                } else {
                    break;
                }
            }
            let exponente: i32 = exp_texto.parse().unwrap_or(0);

            // Construir coeff a partir de dígitos significativos
            let digitos_texto = format!("{}{}", parte_entera, parte_fraccion);
            let digitos_fraccionarios = parte_fraccion.len() as i32;
            // Texto completo del literal, para caer a f64 si no cabe en i128.
            let texto_f64 = format!(
                "{}.{}e{}",
                if parte_entera.is_empty() {
                    "0"
                } else {
                    &parte_entera
                },
                if parte_fraccion.is_empty() {
                    "0"
                } else {
                    &parte_fraccion
                },
                exponente
            );

            if let Ok(coeff) = digitos_texto.parse::<i128>() {
                if exponente >= 0 {
                    if exponente >= digitos_fraccionarios {
                        // coeff * 10^(exponente - digitos_fraccionarios)
                        // Ej: 1.5e3 → partes "1","5", df=1, exp=3 ⇒ coeff=15, multiplier=10^2=100 ⇒ 1500, scale=0
                        let potencia = (exponente - digitos_fraccionarios) as u32;
                        // Sin panic: el corpus decTest usa exponentes enormes
                        // (1e+999999999). Si no entra en i128, va a f64.
                        if let Some(exacto) = 10_i128
                            .checked_pow(potencia)
                            .and_then(|m| coeff.checked_mul(m))
                        {
                            return TokenTipo::LiteralExacto(exacto, 0);
                        }
                    } else {
                        // Ej: 1.55e1 → partes "1","55", df=2, exp=1 ⇒ coeff=155, scale=1
                        let scale = (digitos_fraccionarios - exponente) as u32;
                        return TokenTipo::LiteralExacto(coeff, scale);
                    }
                } else {
                    // exponente negativo: ej 1.5e-2 → partes "1","5", df=1, exp=-2 ⇒ coeff=15, scale=1+2=3
                    let scale = digitos_fraccionarios.saturating_add(-exponente) as u32;
                    return TokenTipo::LiteralExacto(coeff, scale);
                }
            }

            // Fuera del rango exacto (o demasiados dígitos): f64, que es el tipo
            // que el lenguaje ya usa para `Decimal`. Nunca se aborta el compilador.
            if let Ok(valor) = texto_f64.parse::<f64>() {
                return TokenTipo::Decimal {
                    valor,
                    coeff: 0,
                    escala: 0,
                };
            }
            return TokenTipo::Error('0');
        }

        // Sin exponente
        if tiene_punto {
            let digitos_fraccionarios = parte_fraccion.len();
            let digitos_texto = format!("{}{}", parte_entera, parte_fraccion);
            let coeff = digitos_texto.parse::<i128>().ok();
            if digitos_fraccionarios > 15 {
                // Más de 15 decimales → LiteralExacto
                if let Some(coeff) = coeff {
                    return TokenTipo::LiteralExacto(coeff, digitos_fraccionarios as u32);
                } else {
                    return TokenTipo::Error('0');
                }
            } else {
                // Hasta 15 decimales → Decimal(f64), conservando los dígitos
                // exactos para los destinos que no admiten error binario.
                let num_texto = format!("{}.{}", parte_entera, parte_fraccion);
                if let Ok(val) = num_texto.parse::<f64>() {
                    return TokenTipo::Decimal {
                        valor: val,
                        coeff: coeff.unwrap_or(0),
                        escala: digitos_fraccionarios as u32,
                    };
                }
            }
        }

        // Entero sin punto ni exponente
        if let Ok(val) = parte_entera.parse::<i64>() {
            TokenTipo::Numero(val)
        } else {
            TokenTipo::Error(parte_entera.chars().next().unwrap_or('?'))
        }
    }

    /// Lee un caracter literal entre comillas simples: 'a', '\n', etc.
    /// La comilla de apertura ' YA fue consumida por next_token().
    fn leer_caracter(&mut self, linea: usize, columna: usize) -> Result<Option<Token>, ErrorForja> {
        match self.advance() {
            Some('\\') => {
                // Secuencia de escape
                match self.advance() {
                    Some('n') => {
                        self.advance(); // consumir comilla de cierre '
                        Ok(Some(Token::nuevo(
                            TokenTipo::Caracter('\n'),
                            linea,
                            columna,
                        )))
                    }
                    Some('t') => {
                        self.advance();
                        Ok(Some(Token::nuevo(
                            TokenTipo::Caracter('\t'),
                            linea,
                            columna,
                        )))
                    }
                    Some('\\') => {
                        self.advance();
                        Ok(Some(Token::nuevo(
                            TokenTipo::Caracter('\\'),
                            linea,
                            columna,
                        )))
                    }
                    Some('\'') => {
                        // '\''  →  \ escapó la comilla, ahora viene la comilla de cierre
                        if self.advance() == Some('\'') {
                            Ok(Some(Token::nuevo(
                                TokenTipo::Caracter('\''),
                                linea,
                                columna,
                            )))
                        } else {
                            Err(ErrorForja::con_codigo(
                                ErrorTipo::ErrorLexico, linea, columna,
                                Span::punto(columna),
                                "Caracter literal mal formado: falta comilla simple de cierre después de \\'",
                                "Usá: '\\''",
                            ))
                        }
                    }
                    Some('r') => {
                        self.advance();
                        Ok(Some(Token::nuevo(
                            TokenTipo::Caracter('\r'),
                            linea,
                            columna,
                        )))
                    }
                    Some(c) => Err(ErrorForja::con_codigo(
                        ErrorTipo::ErrorLexico,
                        linea,
                        columna,
                        Span::rango(columna, columna + 2),
                        &format!("Secuencia de escape desconocida: '\\{}'", c),
                        "Usá una de: \\n, \\t, \\\\, \\', \\r",
                    )),
                    None => Err(ErrorForja::con_codigo(
                        ErrorTipo::ErrorLexico,
                        linea,
                        columna,
                        Span::punto(columna),
                        "Caracter literal sin cerrar después de \\",
                        "Agregá la comilla simple de cierre, ej: '\\n'",
                    )),
                }
            }
            Some(c) => {
                // Caracter simple: 'a', 'x', etc.
                // Si el siguiente caracter es comilla de cierre, es un char literal
                if self.actual() == Some('\'') {
                    self.advance(); // consumir '
                    Ok(Some(Token::nuevo(TokenTipo::Caracter(c), linea, columna)))
                } else {
                    // Múltiples caracteres: 'texto' → convertir a string
                    let mut s = String::new();
                    s.push(c);
                    loop {
                        match self.advance() {
                            Some('\'') => break, // comilla de cierre
                            Some(ch) => s.push(ch),
                            None => break, // EOF sin cierre
                        }
                    }
                    Ok(Some(Token::nuevo(TokenTipo::Texto(s), linea, columna)))
                }
            }
            None => Err(ErrorForja::con_codigo(
                ErrorTipo::ErrorLexico,
                linea,
                columna,
                Span::punto(columna),
                "Caracter literal vacío (solo ' sin contenido)",
                "Usá: 'a' para un caracter literal.",
            )),
        }
    }

    /// Lee un string entre comillas dobles, manejando interpolación ${}
    fn leer_texto(&mut self) -> Result<TokenTipo, ErrorForja> {
        let mut s = String::new();
        let (start_line, start_col) = (self.linea, self.columna);
        self.advance(); // consume la comilla inicial "

        // Para interpolación: guardamos el primer fragmento para devolverlo,
        // y encolamos el resto (fragmentos intermedios + tokens de expresión)
        // en tokens_pendientes.
        let mut primer_fragmento: Option<String> = None;

        loop {
            match self.actual() {
                Some('"') => {
                    self.advance(); // consume la comilla final "
                    break;
                }
                Some('\\') => {
                    self.advance(); // consume \
                    match self.actual() {
                        Some('n') => {
                            self.advance();
                            s.push('\n');
                        }
                        Some('t') => {
                            self.advance();
                            s.push('\t');
                        }
                        Some('\\') => {
                            self.advance();
                            s.push('\\');
                        }
                        Some('"') => {
                            self.advance();
                            s.push('"');
                        }
                        Some('r') => {
                            self.advance();
                            s.push('\r');
                        }
                        Some('$') => {
                            // \${  →  $ literal (escape de interpolación)
                            self.advance(); // consume $
                            if self.actual() == Some('{') {
                                self.advance(); // consume {
                                s.push_str("${");
                            } else {
                                s.push('$');
                            }
                        }
                        Some('{') => {
                            // \{  →  { literal (escape de interpolación)
                            self.advance(); // consume {
                            s.push('{');
                        }
                        Some(c) => {
                            s.push(c);
                            self.advance();
                        }
                        None => {
                            return Err(ErrorForja::con_codigo(
                                ErrorTipo::ErrorLexico,
                                start_line,
                                start_col,
                                Span::punto(start_col),
                                "Cadena de texto sin cerrar",
                                "Agregá una comilla doble \" al final del texto.",
                            ));
                        }
                    }
                }
                Some('{') => {
                    // `{` es un carácter literal dentro de un string.
                    // La interpolación solo se activa con `${...}` (ver rama `$`).
                    // Esto permite escribir llaves literales, p. ej. en plantillas
                    // de código: "funcion f() -> ${tipo} {\n".
                    s.push('{');
                    self.advance();
                }
                Some('$') => {
                    // Verificar si es ${ (interpolación) o $$ ($ literal)
                    let siguiente = self.fuente.get(self.pos + 1).copied();
                    if siguiente == Some('{') {
                        // === INTERPOLACIÓN ===
                        let (linea_act, col_act) = (self.linea, self.columna);

                        // Guardar el texto acumulado hasta ahora
                        let texto_actual = std::mem::take(&mut s);

                        if primer_fragmento.is_none() {
                            // Primer fragmento: se devuelve como resultado de leer_texto
                            primer_fragmento = Some(texto_actual);
                        } else {
                            // Fragmento intermedio: va a tokens_pendientes
                            self.tokens_pendientes.push(Token::nuevo(
                                TokenTipo::Texto(texto_actual),
                                linea_act,
                                col_act,
                            ));
                        }

                        // Avanzar sobre ${
                        self.advance(); // consume $
                        self.advance(); // consume {

                        // Escanear la expresión dentro de ${...}
                        self.escanear_expresion_interpolada()?;

                        // Continuar escaneando el resto del string
                        continue;
                    } else if siguiente == Some('$') {
                        // $$ → $ literal
                        // Solo consumimos el primer $; el segundo se procesará
                        // en la siguiente iteración (puede ser ${ para interpolación)
                        self.advance(); // consume el primer $
                        s.push('$');
                    } else {
                        self.advance();
                        s.push('$');
                    }
                }
                Some(c) => {
                    s.push(c);
                    self.advance();
                }
                None => {
                    return Err(ErrorForja::con_codigo(
                        ErrorTipo::ErrorLexico,
                        start_line,
                        start_col,
                        Span::punto(start_col),
                        "Cadena de texto sin cerrar",
                        "Agregá una comilla doble \" al final del texto.",
                    ));
                }
            }
        }

        if let Some(primero) = primer_fragmento {
            // Hubo interpolación: el último fragmento (s) va a tokens_pendientes
            let (linea_act, col_act) = (self.linea, self.columna);
            self.tokens_pendientes
                .push(Token::nuevo(TokenTipo::Texto(s), linea_act, col_act));
            // Devolvemos el primer fragmento
            Ok(TokenTipo::Texto(primero))
        } else {
            // No hubo interpolación: comportamiento normal
            Ok(TokenTipo::Texto(s))
        }
    }

    /// Escanea los tokens de una expresión dentro de ${...} y los agrega a tokens_pendientes
    fn escanear_expresion_interpolada(&mut self) -> Result<(), ErrorForja> {
        let mut paren_depth: i32 = 0;
        let mut bracket_depth: i32 = 0;

        loop {
            // Omitir whitespace
            self.skip_whitespace();

            match self.actual() {
                None => {
                    return Err(ErrorForja::con_codigo(
                        ErrorTipo::ErrorLexico,
                        self.linea,
                        self.columna,
                        Span::punto(self.columna),
                        "Interpolación sin cerrar",
                        "Agregá '}' para cerrar la expresión interpolada ${.",
                    ));
                }
                Some('}') => {
                    if paren_depth == 0 && bracket_depth == 0 {
                        self.advance(); // consume }
                        return Ok(());
                    }
                    // Si hay paréntesis o corchetes abiertos, este } probablemente
                    // no es el cierre de la interpolación, sino parte de la expresión.
                    // En Forja no hay bloques dentro de expresiones, así que esto
                    // no debería ocurrir, pero lo manejamos por seguridad.
                    return Err(ErrorForja::con_codigo(
                        ErrorTipo::ErrorLexico,
                        self.linea,
                        self.columna,
                        Span::punto(self.columna),
                        "} inesperado dentro de la expresión interpolada",
                        "Revisá que los paréntesis y corchetes estén balanceados.",
                    ));
                }
                Some('(') => {
                    paren_depth += 1;
                    self.advance();
                    self.tokens_pendientes.push(Token::nuevo(
                        TokenTipo::ParenAbrir,
                        self.linea,
                        self.columna,
                    ));
                }
                Some(')') => {
                    paren_depth -= 1;
                    self.advance();
                    self.tokens_pendientes.push(Token::nuevo(
                        TokenTipo::ParenCerrar,
                        self.linea,
                        self.columna,
                    ));
                }
                Some('[') => {
                    bracket_depth += 1;
                    self.advance();
                    self.tokens_pendientes.push(Token::nuevo(
                        TokenTipo::CorcheteAbrir,
                        self.linea,
                        self.columna,
                    ));
                }
                Some(']') => {
                    bracket_depth -= 1;
                    self.advance();
                    self.tokens_pendientes.push(Token::nuevo(
                        TokenTipo::CorcheteCerrar,
                        self.linea,
                        self.columna,
                    ));
                }
                Some('+') => {
                    self.advance();
                    let tipo_token = if self.actual() == Some('=') {
                        self.advance();
                        TokenTipo::MasIgual
                    } else {
                        TokenTipo::Mas
                    };
                    self.tokens_pendientes
                        .push(Token::nuevo(tipo_token, self.linea, self.columna));
                }
                Some('-') => {
                    self.advance();
                    let tipo_token = if self.actual() == Some('=') {
                        self.advance();
                        TokenTipo::MenosIgual
                    } else {
                        TokenTipo::Menos
                    };
                    self.tokens_pendientes
                        .push(Token::nuevo(tipo_token, self.linea, self.columna));
                }
                Some('*') => {
                    self.advance();
                    let tipo_token = if self.actual() == Some('=') {
                        self.advance();
                        TokenTipo::PorIgual
                    } else {
                        TokenTipo::Por
                    };
                    self.tokens_pendientes
                        .push(Token::nuevo(tipo_token, self.linea, self.columna));
                }
                Some('%') => {
                    self.advance();
                    let tipo_token = if self.actual() == Some('=') {
                        self.advance();
                        TokenTipo::PorcentajeIgual
                    } else {
                        TokenTipo::Porcentaje
                    };
                    self.tokens_pendientes
                        .push(Token::nuevo(tipo_token, self.linea, self.columna));
                }
                Some('/') => {
                    self.advance();
                    let tipo_token = if self.actual() == Some('=') {
                        self.advance();
                        TokenTipo::DivididoIgual
                    } else {
                        TokenTipo::Dividido
                    };
                    self.tokens_pendientes
                        .push(Token::nuevo(tipo_token, self.linea, self.columna));
                }
                Some('.') => {
                    self.advance();
                    self.tokens_pendientes.push(Token::nuevo(
                        TokenTipo::Punto,
                        self.linea,
                        self.columna,
                    ));
                }
                Some(',') => {
                    self.advance();
                    self.tokens_pendientes.push(Token::nuevo(
                        TokenTipo::Coma,
                        self.linea,
                        self.columna,
                    ));
                }
                Some('=') => {
                    self.advance();
                    if self.actual() == Some('=') {
                        self.advance();
                        self.tokens_pendientes.push(Token::nuevo(
                            TokenTipo::IgualIgual,
                            self.linea,
                            self.columna,
                        ));
                    } else {
                        self.tokens_pendientes.push(Token::nuevo(
                            TokenTipo::Igual,
                            self.linea,
                            self.columna,
                        ));
                    }
                }
                Some('!') => {
                    self.advance();
                    if self.actual() == Some('=') {
                        self.advance();
                        self.tokens_pendientes.push(Token::nuevo(
                            TokenTipo::Diferente,
                            self.linea,
                            self.columna,
                        ));
                    } else {
                        self.tokens_pendientes.push(Token::nuevo(
                            TokenTipo::No,
                            self.linea,
                            self.columna,
                        ));
                    }
                }
                Some('>') => {
                    self.advance();
                    if self.actual() == Some('=') {
                        self.advance();
                        self.tokens_pendientes.push(Token::nuevo(
                            TokenTipo::MayorIgual,
                            self.linea,
                            self.columna,
                        ));
                    } else {
                        self.tokens_pendientes.push(Token::nuevo(
                            TokenTipo::Mayor,
                            self.linea,
                            self.columna,
                        ));
                    }
                }
                Some('<') => {
                    self.advance();
                    if self.actual() == Some('=') {
                        self.advance();
                        self.tokens_pendientes.push(Token::nuevo(
                            TokenTipo::MenorIgual,
                            self.linea,
                            self.columna,
                        ));
                    } else {
                        self.tokens_pendientes.push(Token::nuevo(
                            TokenTipo::Menor,
                            self.linea,
                            self.columna,
                        ));
                    }
                }
                Some('&') => {
                    self.advance();
                    if self.actual() == Some('&') {
                        self.advance();
                        self.tokens_pendientes.push(Token::nuevo(
                            TokenTipo::Y,
                            self.linea,
                            self.columna,
                        ));
                    } else {
                        self.tokens_pendientes.push(Token::nuevo(
                            TokenTipo::Amp,
                            self.linea,
                            self.columna,
                        ));
                    }
                }
                Some('|') => {
                    self.advance();
                    if self.actual() == Some('|') {
                        self.advance();
                        self.tokens_pendientes.push(Token::nuevo(
                            TokenTipo::O,
                            self.linea,
                            self.columna,
                        ));
                    } else {
                        return Err(ErrorForja::con_codigo(
                            ErrorTipo::ErrorLexico,
                            self.linea,
                            self.columna,
                            Span::punto(self.columna),
                            "Carácter '|' inesperado dentro de interpolación. ¿Quizás quisiste escribir '||'?",
                            "Usá '||' para el operador O lógico.",
                        ));
                    }
                }
                Some(':') => {
                    self.advance();
                    self.tokens_pendientes.push(Token::nuevo(
                        TokenTipo::DosPuntos,
                        self.linea,
                        self.columna,
                    ));
                }
                Some('?') => {
                    self.advance();
                    self.tokens_pendientes.push(Token::nuevo(
                        TokenTipo::Interrogacion,
                        self.linea,
                        self.columna,
                    ));
                }
                Some('\'') => {
                    // String entre comillas simples dentro de interpolación: 'texto'
                    let (linea_act, col_act) = (self.linea, self.columna);
                    self.advance(); // consumir comilla de apertura '
                    let mut contenido = String::new();
                    loop {
                        match self.actual() {
                            Some('\'') => {
                                self.advance(); // consumir comilla de cierre '
                                break;
                            }
                            Some(ch) => {
                                contenido.push(ch);
                                self.advance();
                            }
                            None => {
                                return Err(ErrorForja::con_codigo(
                                    ErrorTipo::ErrorLexico,
                                    linea_act,
                                    col_act,
                                    Span::punto(col_act),
                                    "String entre comillas simples sin cerrar",
                                    "Agregá ' al final del texto.",
                                ));
                            }
                        }
                    }
                    self.tokens_pendientes.push(Token::nuevo(
                        TokenTipo::Texto(contenido),
                        linea_act,
                        col_act,
                    ));
                }
                Some('"') => {
                    // String literal anidado dentro de interpolación
                    let tipo_token = self.leer_texto()?;
                    self.tokens_pendientes
                        .push(Token::nuevo(tipo_token, self.linea, self.columna));
                }
                _ => {
                    let ch = self.actual().unwrap();
                    if ch.is_ascii_digit() {
                        let tipo_token = self.leer_numero();
                        self.tokens_pendientes.push(Token::nuevo(
                            tipo_token,
                            self.linea,
                            self.columna,
                        ));
                    } else if ch.is_alphabetic() || ch == '_' {
                        // Dentro de interpolación, todos los identificadores/keywords se tratan
                        // como identificadores para que el parser pueda procesarlos como expresiones.
                        // Si devolviéramos keywords (ej: TokenKind::Tipo, TokenKind::Funcion),
                        // el parser los interpretaría como declaraciones en lugar de expresiones.
                        // Reutilizar string_buf para identificadores en interpolación
                        self.buffer_texto.clear();
                        while let Some(c) = self.actual() {
                            if c.is_alphanumeric() || c == '_' {
                                self.buffer_texto.push(c);
                                self.advance();
                            } else {
                                break;
                            }
                        }
                        // Los literales booleanos/nulo conservan su token: como
                        // identificadores caían en "variable no declarada".
                        let tipo_token = match self.buffer_texto.as_str() {
                            "este" => TokenTipo::Este,
                            "verdadero" => TokenTipo::Verdadero,
                            "falso" => TokenTipo::Falso,
                            "nulo" => TokenTipo::Nulo,
                            _ => TokenTipo::Identificador(self.buffer_texto.clone()),
                        };
                        self.tokens_pendientes.push(Token::nuevo(
                            tipo_token,
                            self.linea,
                            self.columna,
                        ));
                    } else {
                        // Carácter desconocido, avanzar
                        return Err(ErrorForja::con_codigo(
                            ErrorTipo::ErrorLexico,
                            self.linea,
                            self.columna,
                            Span::punto(self.columna),
                            &format!("Carácter no reconocido dentro de interpolación: '{}'", ch),
                            "Revisá que la expresión dentro de ${} sea válida.",
                        ));
                    }
                }
            }
        }
    }

    /// Procesa el símbolo & (ampersand) o && (Y lógico)
    fn leer_ampersand(&mut self) -> TokenTipo {
        self.advance(); // consume &
        if self.actual() == Some('&') {
            self.advance();
            TokenTipo::Y
        } else {
            TokenTipo::Amp
        }
    }

    /// Genera el siguiente token
    fn next_token(&mut self) -> Result<Option<Token>, ErrorForja> {
        // Verificar si hay tokens pendientes de interpolación
        if !self.tokens_pendientes.is_empty() {
            return Ok(Some(self.tokens_pendientes.remove(0)));
        }

        let (linea, columna) = (self.linea, self.columna);
        let ch = match self.actual() {
            Some(c) => c,
            None => return Ok(None),
        };

        let tipo_token = match ch {
            // Símbolos de un solo caracter
            '{' => {
                self.advance();
                TokenTipo::LlaveAbrir
            }
            '}' => {
                self.advance();
                TokenTipo::LlaveCerrar
            }
            '(' => {
                self.advance();
                TokenTipo::ParenAbrir
            }
            ')' => {
                self.advance();
                TokenTipo::ParenCerrar
            }
            '[' => {
                self.advance();
                TokenTipo::CorcheteAbrir
            }
            ']' => {
                self.advance();
                TokenTipo::CorcheteCerrar
            }
            ',' => {
                self.advance();
                TokenTipo::Coma
            }
            '.' => {
                self.advance();
                TokenTipo::Punto
            }
            ':' => {
                self.advance();
                TokenTipo::DosPuntos
            }
            ';' => {
                self.advance();
                TokenTipo::PuntoComa
            }

            // & (referencia)
            '&' => self.leer_ampersand(),

            // Operadores aritméticos (y su forma de asignación compuesta)
            '+' => {
                self.advance();
                if self.actual() == Some('=') {
                    self.advance();
                    TokenTipo::MasIgual
                } else {
                    TokenTipo::Mas
                }
            }
            '-' => {
                self.advance();
                if self.actual() == Some('=') {
                    self.advance();
                    TokenTipo::MenosIgual
                } else {
                    TokenTipo::Menos
                }
            }
            '*' => {
                self.advance();
                if self.actual() == Some('=') {
                    self.advance();
                    TokenTipo::PorIgual
                } else {
                    TokenTipo::Por
                }
            }
            '%' => {
                self.advance();
                if self.actual() == Some('=') {
                    self.advance();
                    TokenTipo::PorcentajeIgual
                } else {
                    TokenTipo::Porcentaje
                }
            }
            '/' => {
                // Detectar doc comment: ///
                if self.fuente.get(self.pos + 1) == Some(&'/')
                    && self.fuente.get(self.pos + 2) == Some(&'/')
                {
                    self.advance(); // consume primer /
                    self.advance(); // consume segundo /
                    self.advance(); // consume tercer /
                                    // Leer contenido del doc comment hasta nueva línea
                    let mut doc = String::new();
                    while let Some(ch) = self.actual() {
                        if ch == '\n' || ch == '\r' {
                            break;
                        }
                        self.advance();
                        doc.push(ch);
                    }
                    return Ok(Some(Token::nuevo(
                        TokenTipo::DocComment(doc.trim().to_string()),
                        linea,
                        columna,
                    )));
                }
                // Si es // es comentario, pero skip_comentarios ya lo maneja
                // Aquí llegamos si es un / como operador
                self.advance();
                if self.actual() == Some('=') {
                    self.advance();
                    TokenTipo::DivididoIgual
                } else {
                    TokenTipo::Dividido
                }
            }

            // Operadores relacionales y lógicos
            '>' => {
                self.advance();
                if self.actual() == Some('=') {
                    self.advance();
                    TokenTipo::MayorIgual
                } else {
                    TokenTipo::Mayor
                }
            }
            '<' => {
                self.advance();
                if self.actual() == Some('=') {
                    self.advance();
                    TokenTipo::MenorIgual
                } else {
                    TokenTipo::Menor
                }
            }
            '=' => {
                self.advance();
                if self.actual() == Some('=') {
                    self.advance();
                    TokenTipo::IgualIgual
                } else {
                    TokenTipo::Igual
                }
            }
            '!' => {
                self.advance();
                if self.actual() == Some('=') {
                    self.advance();
                    TokenTipo::Diferente
                } else {
                    TokenTipo::No
                }
            }
            '|' => {
                self.advance();
                if self.actual() == Some('|') {
                    self.advance();
                    TokenTipo::O
                } else {
                    TokenTipo::Pipe
                }
            }

            // Arroba para atributos @derive, @test, etc.
            '@' => {
                self.advance();
                TokenTipo::Arroba
            }

            // Operador de propagación de errores ?
            '?' => {
                self.advance();
                TokenTipo::Interrogacion
            }

            // Comentario estilo Python/Raven: # hasta nueva línea
            '#' => {
                while let Some(c) = self.actual() {
                    if c == '\n' || c == '\r' {
                        break;
                    }
                    self.advance();
                }
                // Consumir whitespace (incluye el salto de línea) y continuar.
                // Hace falta volver a pasar por `skip_comentarios`: los `//` se
                // omiten en `tokenize()`, no en `next_token()`, así que sin esto
                // un `// …` en la línea siguiente a un `#` se lexeaba como dos
                // divisiones y su texto como código.
                self.skip_whitespace();
                self.skip_comentarios();
                return self.next_token();
            }

            // Números
            _ if ch.is_ascii_digit() => self.leer_numero(),

            // Identificadores y keywords
            _ if ch.is_alphabetic() || ch == '_' => self.leer_identificador_o_keyword(),

            // Comilla simple: puede ser caracter literal 'a' o string 'hola'
            '\'' => {
                self.advance(); // consumir comilla de apertura '
                                // Verificar si es string de varios caracteres o caracter literal
                                // 'a' → 1 char, siguiente es '. 'hola' → múltiples chars
                if self.actual().is_none_or(|c| c == '\'') {
                    // ' vacío o '' → tratar como caracter
                    return self.leer_caracter(linea, columna);
                }
                // Intentar leer como string entre comillas simples
                let saved_pos = self.pos;
                let saved_linea = self.linea;
                let saved_col = self.columna;
                let mut content = String::new();
                let mut es_multilinea = false;
                while let Some(ch) = self.actual() {
                    if ch == '\'' {
                        if !es_multilinea {
                            // Solo un caracter -> es caracter literal
                            self.pos = saved_pos;
                            self.linea = saved_linea;
                            self.columna = saved_col;
                            return self.leer_caracter(linea, columna);
                        }
                        self.advance(); // consumir comilla de cierre '
                        return Ok(Some(Token::nuevo(
                            TokenTipo::Texto(content),
                            linea,
                            columna,
                        )));
                    }
                    if ch == '\n' || ch == '\r' {
                        break;
                    }
                    content.push(ch);
                    self.advance();
                    es_multilinea = true;
                }
                // No se encontró cierre - restaurar y tratar como caracter
                self.pos = saved_pos;
                self.linea = saved_linea;
                self.columna = saved_col;
                return self.leer_caracter(linea, columna);
            }

            // Texto (strings) con comillas dobles
            '"' => {
                return self
                    .leer_texto()
                    .map(|kind| Some(Token::nuevo(kind, linea, columna)));
            }

            // Carácter desconocido
            _ => {
                self.advance();
                return Err(ErrorForja::con_codigo(
                    ErrorTipo::ErrorLexico,
                    linea,
                    columna,
                    Span::punto(columna),
                    &format!("Carácter no reconocido: '{}'", ch),
                    "Revisá que no haya caracteres extraños. ¿Quizás es un typo?",
                ));
            }
        };

        Ok(Some(Token::nuevo(tipo_token, linea, columna)))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_tokenize_variable() {
        let fuente = "variable x = 5";
        let mut lexer = Lexer::new(fuente);
        let tokens = lexer.tokenize().unwrap();
        assert_eq!(tokens[0].kind, TokenTipo::Variable);
        assert_eq!(tokens[1].kind, TokenTipo::Identificador("x".to_string()));
        assert_eq!(tokens[2].kind, TokenTipo::Igual);
        assert_eq!(tokens[3].kind, TokenTipo::Numero(5));
        assert_eq!(tokens[4].kind, TokenTipo::EOF);
    }

    #[test]
    fn test_tokenize_mut() {
        let fuente = "variable mut x = 10";
        let mut lexer = Lexer::new(fuente);
        let tokens = lexer.tokenize().unwrap();
        assert_eq!(tokens[0].kind, TokenTipo::Variable);
        assert_eq!(tokens[1].kind, TokenTipo::Mut);
        assert_eq!(tokens[2].kind, TokenTipo::Identificador("x".to_string()));
        assert_eq!(tokens[3].kind, TokenTipo::Igual);
        assert_eq!(tokens[4].kind, TokenTipo::Numero(10));
    }

    #[test]
    fn test_tokenize_si_sino() {
        let fuente = "si (x > 0) { } sino { }";
        let mut lexer = Lexer::new(fuente);
        let tokens = lexer.tokenize().unwrap();
        assert_eq!(tokens[0].kind, TokenTipo::Si);
        assert_eq!(tokens[1].kind, TokenTipo::ParenAbrir);
        assert_eq!(tokens[2].kind, TokenTipo::Identificador("x".to_string()));
        assert_eq!(tokens[3].kind, TokenTipo::Mayor);
        assert_eq!(tokens[4].kind, TokenTipo::Numero(0));
        assert_eq!(tokens[5].kind, TokenTipo::ParenCerrar);
        assert_eq!(tokens[6].kind, TokenTipo::LlaveAbrir);
        assert_eq!(tokens[7].kind, TokenTipo::LlaveCerrar);
        assert_eq!(tokens[8].kind, TokenTipo::Sino);
        assert_eq!(tokens[9].kind, TokenTipo::LlaveAbrir);
        assert_eq!(tokens[10].kind, TokenTipo::LlaveCerrar);
    }

    #[test]
    fn test_tokenize_bucles() {
        let fuente = "mientras (verdadero) { } para (i = 0; i < 10; i = i + 1) { } repetir (5) { }";
        let mut lexer = Lexer::new(fuente);
        let tokens = lexer.tokenize().unwrap();
        // mientras (verdadero) { }
        assert_eq!(tokens[0].kind, TokenTipo::Mientras);
        assert_eq!(tokens[1].kind, TokenTipo::ParenAbrir);
        assert_eq!(tokens[2].kind, TokenTipo::Verdadero);
        assert_eq!(tokens[3].kind, TokenTipo::ParenCerrar);
        assert_eq!(tokens[4].kind, TokenTipo::LlaveAbrir);
        assert_eq!(tokens[5].kind, TokenTipo::LlaveCerrar);
        // para (i = 0; ...)
        assert_eq!(tokens[6].kind, TokenTipo::Para);
        // repetir (5) { }
        assert_eq!(tokens[24].kind, TokenTipo::Repetir);
        assert_eq!(tokens[25].kind, TokenTipo::ParenAbrir);
        assert_eq!(tokens[26].kind, TokenTipo::Numero(5));
    }

    #[test]
    fn test_tokenize_clase() {
        let fuente = "clase Persona { }";
        let mut lexer = Lexer::new(fuente);
        let tokens = lexer.tokenize().unwrap();
        assert_eq!(tokens[0].kind, TokenTipo::Clase);
        assert_eq!(
            tokens[1].kind,
            TokenTipo::Identificador("Persona".to_string())
        );
    }

    #[test]
    fn test_tokenize_ownership() {
        let fuente = "prestado &x";
        let mut lexer = Lexer::new(fuente);
        let tokens = lexer.tokenize().unwrap();
        assert_eq!(tokens[0].kind, TokenTipo::Prestado);
        assert_eq!(tokens[1].kind, TokenTipo::Amp);
        assert_eq!(tokens[2].kind, TokenTipo::Identificador("x".to_string()));
    }

    #[test]
    fn test_tokenize_escribir() {
        let fuente = "escribir(\"Hola mundo\")";
        let mut lexer = Lexer::new(fuente);
        let tokens = lexer.tokenize().unwrap();
        assert_eq!(tokens[0].kind, TokenTipo::Escribir);
        assert_eq!(tokens[1].kind, TokenTipo::ParenAbrir);
        assert_eq!(tokens[2].kind, TokenTipo::Texto("Hola mundo".to_string()));
        assert_eq!(tokens[3].kind, TokenTipo::ParenCerrar);
    }

    #[test]
    fn test_tokenize_comentarios() {
        let fuente = "variable x = 5 // esto es un comentario\ny = 3";
        let mut lexer = Lexer::new(fuente);
        let tokens = lexer.tokenize().unwrap();
        assert_eq!(tokens[0].kind, TokenTipo::Variable);
        assert_eq!(tokens[4].kind, TokenTipo::Identificador("y".to_string()));
    }

    #[test]
    fn test_comentario_almohadilla_no_rompe_comentario_siguiente() {
        // Un `#` seguido de un `//` no debe lexear el `//` como dos divisiones
        // ni el texto del comentario como código (bug de `next_token`).
        let fuente = "#\n// hola mundo\nvariable x = 5";
        let mut lexer = Lexer::new(fuente);
        let tokens = lexer.tokenize().unwrap();
        assert_eq!(tokens[0].kind, TokenTipo::Variable);
        assert!(
            !tokens
                .iter()
                .any(|t| matches!(&t.kind, TokenTipo::Identificador(n) if n == "hola")),
            "el texto del comentario no debe ser un identificador: {tokens:?}"
        );
    }

    #[test]
    #[allow(clippy::approx_constant)]
    fn test_tokenize_numeros() {
        let fuente = "42 2.5";
        let mut lexer = Lexer::new(fuente);
        let tokens = lexer.tokenize().unwrap();
        assert_eq!(tokens[0].kind, TokenTipo::Numero(42));
        assert_eq!(
            tokens[1].kind,
            TokenTipo::Decimal {
                valor: 2.5,
                coeff: 25,
                escala: 1,
            }
        );
    }

    #[test]
    fn test_tokenize_operadores_relacionales() {
        let fuente = ">= <= == !=";
        let mut lexer = Lexer::new(fuente);
        let tokens = lexer.tokenize().unwrap();
        assert_eq!(tokens[0].kind, TokenTipo::MayorIgual);
        assert_eq!(tokens[1].kind, TokenTipo::MenorIgual);
        assert_eq!(tokens[2].kind, TokenTipo::IgualIgual);
        assert_eq!(tokens[3].kind, TokenTipo::Diferente);
    }

    #[test]
    fn test_tokenize_error_cadena_sin_cerrar() {
        let fuente = "variable msg = \"hola";
        let mut lexer = Lexer::new(fuente);
        let resultado = lexer.tokenize();
        assert!(resultado.is_err());
    }

    // =====================================================
    // Tests de String Interpolation ${}
    // =====================================================

    #[test]
    fn texto_interpolacion_simple() {
        let fuente = r#"escribir("Hola ${nombre}")"#;
        let mut lexer = Lexer::new(fuente);
        let tokens = lexer.tokenize().unwrap();
        assert_eq!(tokens[0].kind, TokenTipo::Escribir);
        assert_eq!(tokens[1].kind, TokenTipo::ParenAbrir);
        assert_eq!(tokens[2].kind, TokenTipo::Texto("Hola ".to_string()));
        assert_eq!(
            tokens[3].kind,
            TokenTipo::Identificador("nombre".to_string())
        );
        assert_eq!(tokens[4].kind, TokenTipo::Texto("".to_string()));
        assert_eq!(tokens[5].kind, TokenTipo::ParenCerrar);
        assert_eq!(tokens[6].kind, TokenTipo::EOF);
    }

    #[test]
    fn texto_interpolacion_multiple() {
        let fuente = r#"escribir("Hola ${nombre}, edad ${edad}")"#;
        let mut lexer = Lexer::new(fuente);
        let tokens = lexer.tokenize().unwrap();
        assert_eq!(tokens[0].kind, TokenTipo::Escribir);
        assert_eq!(tokens[1].kind, TokenTipo::ParenAbrir);
        assert_eq!(tokens[2].kind, TokenTipo::Texto("Hola ".to_string()));
        assert_eq!(
            tokens[3].kind,
            TokenTipo::Identificador("nombre".to_string())
        );
        assert_eq!(tokens[4].kind, TokenTipo::Texto(", edad ".to_string()));
        assert_eq!(tokens[5].kind, TokenTipo::Identificador("edad".to_string()));
        assert_eq!(tokens[6].kind, TokenTipo::Texto("".to_string()));
        assert_eq!(tokens[7].kind, TokenTipo::ParenCerrar);
    }

    #[test]
    fn texto_sin_interpolacion() {
        let fuente = r#"escribir("Hola mundo")"#;
        let mut lexer = Lexer::new(fuente);
        let tokens = lexer.tokenize().unwrap();
        assert_eq!(tokens[0].kind, TokenTipo::Escribir);
        assert_eq!(tokens[1].kind, TokenTipo::ParenAbrir);
        assert_eq!(tokens[2].kind, TokenTipo::Texto("Hola mundo".to_string()));
        assert_eq!(tokens[3].kind, TokenTipo::ParenCerrar);
    }

    #[test]
    fn texto_interpolacion_escapada() {
        let fuente = r#"escribir("Hola \${nombre}")"#;
        let mut lexer = Lexer::new(fuente);
        let tokens = lexer.tokenize().unwrap();
        // \${ debe tratarse como literal ${, sin interpolar
        assert_eq!(tokens[0].kind, TokenTipo::Escribir);
        assert_eq!(tokens[1].kind, TokenTipo::ParenAbrir);
        assert_eq!(
            tokens[2].kind,
            TokenTipo::Texto("Hola ${nombre}".to_string())
        );
        assert_eq!(tokens[3].kind, TokenTipo::ParenCerrar);
    }

    #[test]
    fn texto_llave_literal() {
        // `{` sin `$` es un carácter literal (no interpolación directa).
        let fuente = r#"escribir("funcion f() -> ${tipo} {\n")"#;
        let mut lexer = Lexer::new(fuente);
        let tokens = lexer.tokenize().unwrap();
        assert_eq!(tokens[0].kind, TokenTipo::Escribir);
        assert_eq!(tokens[1].kind, TokenTipo::ParenAbrir);
        assert_eq!(
            tokens[2].kind,
            TokenTipo::Texto("funcion f() -> ".to_string())
        );
        assert_eq!(tokens[3].kind, TokenTipo::Identificador("tipo".to_string()));
        assert_eq!(tokens[4].kind, TokenTipo::Texto(" {\n".to_string()));
        assert_eq!(tokens[5].kind, TokenTipo::ParenCerrar);
    }

    #[test]
    fn texto_llaves_literales_simples() {
        // Un string con llaves literales y sin interpolación se preserva tal cual.
        let fuente = r#"escribir("{ \"clave\": 1 }")"#;
        let mut lexer = Lexer::new(fuente);
        let tokens = lexer.tokenize().unwrap();
        assert_eq!(tokens[0].kind, TokenTipo::Escribir);
        assert_eq!(tokens[1].kind, TokenTipo::ParenAbrir);
        assert_eq!(
            tokens[2].kind,
            TokenTipo::Texto("{ \"clave\": 1 }".to_string())
        );
        assert_eq!(tokens[3].kind, TokenTipo::ParenCerrar);
    }

    #[test]
    fn texto_interpolacion_doble_dolar() {
        let fuente = r#"escribir("$${nombre}")"#;
        let mut lexer = Lexer::new(fuente);
        let tokens = lexer.tokenize().unwrap();
        // $$ debe producir $ literal, y luego ${nombre} es interpolación
        assert_eq!(tokens[0].kind, TokenTipo::Escribir);
        assert_eq!(tokens[1].kind, TokenTipo::ParenAbrir);
        assert_eq!(tokens[2].kind, TokenTipo::Texto("$".to_string()));
        assert_eq!(
            tokens[3].kind,
            TokenTipo::Identificador("nombre".to_string())
        );
        assert_eq!(tokens[4].kind, TokenTipo::Texto("".to_string()));
        assert_eq!(tokens[5].kind, TokenTipo::ParenCerrar);
    }

    #[test]
    fn texto_interpolacion_con_expresion() {
        let fuente = r#"escribir("Resultado: ${a + b}")"#;
        let mut lexer = Lexer::new(fuente);
        let tokens = lexer.tokenize().unwrap();
        assert_eq!(tokens[0].kind, TokenTipo::Escribir);
        assert_eq!(tokens[1].kind, TokenTipo::ParenAbrir);
        assert_eq!(tokens[2].kind, TokenTipo::Texto("Resultado: ".to_string()));
        assert_eq!(tokens[3].kind, TokenTipo::Identificador("a".to_string()));
        assert_eq!(tokens[4].kind, TokenTipo::Mas);
        assert_eq!(tokens[5].kind, TokenTipo::Identificador("b".to_string()));
        assert_eq!(tokens[6].kind, TokenTipo::Texto("".to_string()));
        assert_eq!(tokens[7].kind, TokenTipo::ParenCerrar);
    }

    #[test]
    fn texto_interpolacion_con_acceso_miembro() {
        let fuente = r#"escribir("${persona.nombre}")"#;
        let mut lexer = Lexer::new(fuente);
        let tokens = lexer.tokenize().unwrap();
        assert_eq!(tokens[0].kind, TokenTipo::Escribir);
        assert_eq!(tokens[1].kind, TokenTipo::ParenAbrir);
        assert_eq!(tokens[2].kind, TokenTipo::Texto("".to_string()));
        assert_eq!(
            tokens[3].kind,
            TokenTipo::Identificador("persona".to_string())
        );
        assert_eq!(tokens[4].kind, TokenTipo::Punto);
        assert_eq!(
            tokens[5].kind,
            TokenTipo::Identificador("nombre".to_string())
        );
        assert_eq!(tokens[6].kind, TokenTipo::Texto("".to_string()));
        assert_eq!(tokens[7].kind, TokenTipo::ParenCerrar);
    }

    #[test]
    fn texto_interpolacion_con_funcion() {
        let fuente = r#"escribir("${saludar(nombre)}")"#;
        let mut lexer = Lexer::new(fuente);
        let tokens = lexer.tokenize().unwrap();
        assert_eq!(tokens[0].kind, TokenTipo::Escribir);
        assert_eq!(tokens[1].kind, TokenTipo::ParenAbrir);
        assert_eq!(tokens[2].kind, TokenTipo::Texto("".to_string()));
        assert_eq!(
            tokens[3].kind,
            TokenTipo::Identificador("saludar".to_string())
        );
        assert_eq!(tokens[4].kind, TokenTipo::ParenAbrir);
        assert_eq!(
            tokens[5].kind,
            TokenTipo::Identificador("nombre".to_string())
        );
        assert_eq!(tokens[6].kind, TokenTipo::ParenCerrar);
        assert_eq!(tokens[7].kind, TokenTipo::Texto("".to_string()));
        assert_eq!(tokens[8].kind, TokenTipo::ParenCerrar);
    }

    #[test]
    fn texto_interpolacion_vacia() {
        let fuente = r#"escribir("${x}")"#;
        let mut lexer = Lexer::new(fuente);
        let tokens = lexer.tokenize().unwrap();
        assert_eq!(tokens[0].kind, TokenTipo::Escribir);
        assert_eq!(tokens[1].kind, TokenTipo::ParenAbrir);
        assert_eq!(tokens[2].kind, TokenTipo::Texto("".to_string()));
        assert_eq!(tokens[3].kind, TokenTipo::Identificador("x".to_string()));
        assert_eq!(tokens[4].kind, TokenTipo::Texto("".to_string()));
        assert_eq!(tokens[5].kind, TokenTipo::ParenCerrar);
    }
}

/// Comentario del código fuente, con su ubicación y el token que le sigue
/// (para poder reinsertarlo al reformatear sin perder el orden).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Comentario {
    pub linea: usize,
    pub columna: usize,
    pub texto: String,
    pub bloque: bool,
    /// Clave del siguiente token significativo (excluye doc comments y EOF).
    pub siguiente_token: Option<String>,
    /// Aparición (0-based) de esa clave en el flujo de tokens original.
    pub siguiente_ocurrencia: usize,
}

/// Extrae los comentarios (`//`, `///` y `/* */`) del fuente, ignorando los
/// marcadores que aparecen dentro de strings o literales de carácter.
///
/// Es la base de el formatter reconstruye desde el AST (que no conserva
/// comentarios), así que se reinsertan por línea del token siguiente.
pub fn extraer_comentarios(fuente: &str) -> Vec<Comentario> {
    struct Crudo {
        linea: usize,
        columna: usize,
        fin_linea: usize,
        fin_columna: usize,
        texto: String,
        bloque: bool,
    }

    let chars: Vec<char> = fuente.chars().collect();
    let mut crudos: Vec<Crudo> = Vec::new();
    let mut i = 0usize;
    let mut linea = 1usize;
    let mut columna = 1usize;

    while i < chars.len() {
        let c = chars[i];
        match c {
            '"' => {
                i += 1;
                columna += 1;
                while i < chars.len() {
                    match chars[i] {
                        '\\' => {
                            i += 1;
                            columna += 1;
                            if i < chars.len() {
                                if chars[i] == '\n' {
                                    linea += 1;
                                    columna = 1;
                                } else {
                                    columna += 1;
                                }
                                i += 1;
                            }
                        }
                        '"' => {
                            i += 1;
                            columna += 1;
                            break;
                        }
                        '\n' => {
                            linea += 1;
                            columna = 1;
                            i += 1;
                        }
                        _ => {
                            i += 1;
                            columna += 1;
                        }
                    }
                }
            }
            '\'' => {
                // Literal de carácter: saltar hasta la comilla de cierre en la
                // misma línea (el lexer también acepta 'texto').
                let (l0, c0) = (linea, columna);
                let mut j = i + 1;
                let mut cerrado = false;
                while j < chars.len() && chars[j] != '\n' {
                    if chars[j] == '\\' {
                        j += 2;
                        continue;
                    }
                    if chars[j] == '\'' {
                        cerrado = true;
                        break;
                    }
                    j += 1;
                }
                if cerrado {
                    while i <= j && i < chars.len() {
                        if chars[i] == '\n' {
                            linea += 1;
                            columna = 1;
                        } else {
                            columna += 1;
                        }
                        i += 1;
                    }
                } else {
                    linea = l0;
                    columna = c0;
                    i += 1;
                    columna += 1;
                }
            }
            '/' if chars.get(i + 1) == Some(&'/') => {
                let (li, co) = (linea, columna);
                let inicio = i;
                while i < chars.len() && chars[i] != '\n' {
                    i += 1;
                    columna += 1;
                }
                let texto: String = chars[inicio..i].iter().collect();
                crudos.push(Crudo {
                    linea: li,
                    columna: co,
                    fin_linea: linea,
                    fin_columna: columna,
                    texto,
                    bloque: false,
                });
            }
            '/' if chars.get(i + 1) == Some(&'*') => {
                let (li, co) = (linea, columna);
                let inicio = i;
                i += 2;
                columna += 2;
                while i < chars.len() {
                    if chars[i] == '*' && chars.get(i + 1) == Some(&'/') {
                        i += 2;
                        columna += 2;
                        break;
                    }
                    if chars[i] == '\n' {
                        linea += 1;
                        columna = 1;
                    } else {
                        columna += 1;
                    }
                    i += 1;
                }
                let texto: String = chars[inicio..i].iter().collect();
                crudos.push(Crudo {
                    linea: li,
                    columna: co,
                    fin_linea: linea,
                    fin_columna: columna,
                    texto,
                    bloque: true,
                });
            }
            '\n' => {
                linea += 1;
                columna = 1;
                i += 1;
            }
            _ => {
                i += 1;
                columna += 1;
            }
        }
    }

    // Tokens significativos (sin doc comments ni EOF) para asociar cada
    // comentario con el token que lo sigue.
    let mut tokens: Vec<(usize, usize, String)> = Vec::new();
    if let Ok(lista) = Lexer::new(fuente).tokenize() {
        for t in lista {
            if matches!(t.kind, TokenTipo::DocComment(_) | TokenTipo::EOF) {
                continue;
            }
            tokens.push((t.linea, t.columna, format!("{:?}", t.kind)));
        }
    }

    let mut resultado = Vec::with_capacity(crudos.len());
    for crudo in crudos {
        let idx = tokens
            .iter()
            .position(|(l, c, _)| (*l, *c) > (crudo.fin_linea, crudo.fin_columna));
        let (siguiente_token, siguiente_ocurrencia) = match idx {
            Some(idx) => {
                let clave = tokens[idx].2.clone();
                let previas = tokens[..idx].iter().filter(|(_, _, k)| *k == clave).count();
                (Some(clave), previas)
            }
            None => (None, 0),
        };
        resultado.push(Comentario {
            linea: crudo.linea,
            columna: crudo.columna,
            texto: crudo.texto,
            bloque: crudo.bloque,
            siguiente_token,
            siguiente_ocurrencia,
        });
    }
    resultado
}
