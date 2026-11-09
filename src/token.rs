use std::fmt;

/// Todos los tipos de token que reconoce Forja (fa)
#[derive(Debug, Clone, PartialEq)]
pub enum TokenTipo {
    // === Palabras clave (Keywords) ===
    /// `variable` - declaración de variable (mutable)
    Variable,
    /// `constante` - declaración de constante (inmutable)
    Constante,
    /// `mut` - modificador de mutabilidad
    Mut,
    /// `si` - condicional
    Si,
    /// `sino` - else
    Sino,
    /// `mientras` - bucle while
    Mientras,
    /// `para` - bucle for
    Para,
    /// `repetir` - bucle de repetición
    Repetir,
    /// `romper` - salir de un bucle (break)
    Romper,
    /// `continuar` - siguiente iteración de un bucle (continue)
    Continuar,
    /// `clase` - definición de clase
    Clase,
    /// `constructor` - constructor de clase
    Constructor,
    /// `este` - self / this
    Este,
    /// `nuevo` - instanciación
    Nuevo,
    /// `funcion` - definición de función
    Funcion,
    /// `prestado` - indica parámetro por referencia
    Prestado,
    /// `escribir` - println!
    Escribir,
    /// `leer` - leer entrada del usuario
    Leer,
    /// `BD` - base de datos
    BD,
    /// `verdadero` / `falso` - booleanos
    Verdadero,
    Falso,
    /// `nulo` - null / None
    Nulo,
    /// `retornar` - return
    Retornar,
    /// `externo` / `externa` - importar librería externa (FFI)
    Externo,
    /// `importar` - importar módulo
    Importar,
    /// `tipo` - definir tipo algebraico (enum)
    Tipo,
    /// `coincidir` - pattern matching
    Coincidir,
    /// `caso` - brazo de pattern matching
    Caso,

    /// `hilo` - lanzar un hilo ligero
    Hilo,
    /// `canal` - crear un canal de comunicación
    Canal,
    /// `enviar` - enviar dato a un canal
    Enviar,
    /// `recibir` - recibir dato de un canal
    Recibir,
    /// `unir` - esperar a que un hilo termine
    Unir,
    /// `rasgo` - definición de rasgo (interfaz)
    Rasgo,
    /// `implementa` - implementación de rasgo para una clase
    Implementa,
    /// `donde` - cláusula where/donde (reservado para futuro)
    Donde,
    /// `seleccionar` - selección entre múltiples canales (select)
    Seleccionar,
    /// `tiempo` - rama de timeout en seleccionar
    Tiempo,
    /// `otro` - rama default en seleccionar
    Otro,
    /// `cuando` - bloque observador/reactivo
    Cuando,
    /// `asincrona` - función asincrónica (async fn)
    Asincrona,
    /// `await` - esperar un Future
    Await,

    // === Contratos (Design by Contract) ===
    /// `requiere` - precondición
    Requiere,
    /// `asegura` - postcondición
    Asegura,
    /// `siempre` - invariante de clase
    Siempre,
    /// `resultado` - valor de retorno en postcondiciones (keyword)
    ResultadoKw,
    /// `anterior` - valor anterior en postcondiciones (keyword)
    Anterior,

    // === Tipos de datos ===
    // variantes de tipo predefinido reconocidas por el parser y el LSP
    // (aunque el lexer las emita como identificadores); se conservan como
    // parte de la superficie pública de `TokenKind`.
    /// `Texto` - tipo string
    #[allow(dead_code)]
    TipoTexto,
    /// `Entero` - tipo i64
    #[allow(dead_code)]
    TipoEntero,
    /// `Decimal` - tipo f64
    #[allow(dead_code)]
    TipoDecimal,
    /// `Booleano` - tipo bool
    #[allow(dead_code)]
    TipoBooleano,
    /// `Exacto` - tipo BigDecimal (coeficiente i128, escala u32)
    #[allow(dead_code)]
    TipoExacto,

    // === Símbolos ===
    /// `@` - arroba para atributos/anotaciones
    Arroba,
    /// `&` - referencia (préstamo)
    Amp,
    /// `{` - llave abrir
    LlaveAbrir,
    /// `}` - llave cerrar
    LlaveCerrar,
    /// `(` - paréntesis abrir
    ParenAbrir,
    /// `)` - paréntesis cerrar
    ParenCerrar,
    /// `[` - corchete abrir
    CorcheteAbrir,
    /// `]` - corchete cerrar
    CorcheteCerrar,
    /// `,` - coma
    Coma,
    /// `.` - punto (acceso a miembros)
    Punto,
    /// `:` - dos puntos
    DosPuntos,
    /// `;` - punto y coma
    PuntoComa,
    /// `?` - operador de propagación de errores
    Interrogacion,
    /// `=` - asignación
    Igual,

    // === Operadores aritméticos ===
    /// `+` - suma
    Mas,
    /// `-` - resta
    Menos,
    /// `*` - multiplicación
    Por,
    /// `/` - división
    Dividido,
    /// `%` - módulo
    Porcentaje,

    // === Operadores de asignación compuesta ===
    /// `+=` - suma acumulada
    MasIgual,
    /// `-=` - resta acumulada
    MenosIgual,
    /// `*=` - multiplicación acumulada
    PorIgual,
    /// `/=` - división acumulada
    DivididoIgual,
    /// `%=` - módulo acumulado
    PorcentajeIgual,

    // === Operadores relacionales ===
    /// `>` - mayor que
    Mayor,
    /// `<` - menor que
    Menor,
    /// `>=` - mayor o igual
    MayorIgual,
    /// `<=` - menor o igual
    MenorIgual,
    /// `==` - igualdad
    IgualIgual,
    /// `!=` - diferente
    Diferente,

    // === Operadores lógicos ===
    /// `&&` - Y lógico
    Y,
    /// `||` - O lógico
    O,
    /// `|` - pipe separador de patrones en match
    Pipe,
    /// `!` - NO lógico
    No,

    // === Literales ===
    /// Identificador: nombre de variable, función, clase, etc.
    Identificador(String),
    /// Número entero
    Numero(i64),
    /// Número decimal con punto. Además del f64 se conservan los dígitos
    /// exactos del fuente (`coeff`/`escala`) para que un destino decimal exacto
    /// (`Exacto`, `Empaquetado`, `Moneda`) no herede el error binario de f64.
    Decimal {
        valor: f64,
        coeff: i128,
        escala: u32,
    },
    /// Número exacto (BigDecimal) — coeficiente i128, escala u32 (dígitos decimales)
    LiteralExacto(i128, u32),
    /// Cadena de texto entre comillas dobles
    Texto(String),
    /// Caracter literal entre comillas simples ('a')
    Caracter(char),

    // === Especiales ===
    /// Comentario de documentación (///)
    DocComment(String),
    /// Fin de archivo
    EOF,
    /// Token inválido
    Error(char),
}

impl fmt::Display for TokenTipo {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            TokenTipo::Variable => write!(f, "variable"),
            TokenTipo::Constante => write!(f, "constante"),
            TokenTipo::Mut => write!(f, "mut"),
            TokenTipo::Si => write!(f, "si"),
            TokenTipo::Sino => write!(f, "sino"),
            TokenTipo::Mientras => write!(f, "mientras"),
            TokenTipo::Para => write!(f, "para"),
            TokenTipo::Repetir => write!(f, "repetir"),
            TokenTipo::Romper => write!(f, "romper"),
            TokenTipo::Continuar => write!(f, "continuar"),
            TokenTipo::Clase => write!(f, "clase"),
            TokenTipo::Constructor => write!(f, "constructor"),
            TokenTipo::Este => write!(f, "este"),
            TokenTipo::Nuevo => write!(f, "nuevo"),
            TokenTipo::Funcion => write!(f, "funcion"),
            TokenTipo::Prestado => write!(f, "prestado"),
            TokenTipo::Escribir => write!(f, "escribir"),
            TokenTipo::Leer => write!(f, "leer"),
            TokenTipo::BD => write!(f, "BD"),
            TokenTipo::Verdadero => write!(f, "verdadero"),
            TokenTipo::Falso => write!(f, "falso"),
            TokenTipo::Nulo => write!(f, "nulo"),
            TokenTipo::Retornar => write!(f, "retornar"),
            TokenTipo::Externo => write!(f, "externo"),
            TokenTipo::Importar => write!(f, "importar"),
            TokenTipo::Tipo => write!(f, "tipo"),
            TokenTipo::Coincidir => write!(f, "coincidir"),
            TokenTipo::Caso => write!(f, "caso"),
            TokenTipo::Hilo => write!(f, "hilo"),
            TokenTipo::Canal => write!(f, "canal"),
            TokenTipo::Enviar => write!(f, "enviar"),
            TokenTipo::Recibir => write!(f, "recibir"),
            TokenTipo::Unir => write!(f, "unir"),
            TokenTipo::Rasgo => write!(f, "rasgo"),
            TokenTipo::Implementa => write!(f, "implementa"),
            TokenTipo::Donde => write!(f, "donde"),
            TokenTipo::Seleccionar => write!(f, "seleccionar"),
            TokenTipo::Tiempo => write!(f, "tiempo"),
            TokenTipo::Otro => write!(f, "otro"),
            TokenTipo::Cuando => write!(f, "cuando"),
            TokenTipo::Asincrona => write!(f, "asincrona"),
            TokenTipo::Await => write!(f, "await"),
            TokenTipo::Requiere => write!(f, "requiere"),
            TokenTipo::Asegura => write!(f, "asegura"),
            TokenTipo::Siempre => write!(f, "siempre"),
            TokenTipo::ResultadoKw => write!(f, "resultado"),
            TokenTipo::Anterior => write!(f, "anterior"),
            TokenTipo::TipoTexto => write!(f, "Texto"),
            TokenTipo::TipoEntero => write!(f, "Entero"),
            TokenTipo::TipoDecimal => write!(f, "Decimal"),
            TokenTipo::TipoBooleano => write!(f, "Booleano"),
            TokenTipo::TipoExacto => write!(f, "Exacto"),
            TokenTipo::Arroba => write!(f, "@"),
            TokenTipo::Amp => write!(f, "&"),
            TokenTipo::LlaveAbrir => write!(f, "{{"),
            TokenTipo::LlaveCerrar => write!(f, "}}"),
            TokenTipo::ParenAbrir => write!(f, "("),
            TokenTipo::ParenCerrar => write!(f, ")"),
            TokenTipo::CorcheteAbrir => write!(f, "["),
            TokenTipo::CorcheteCerrar => write!(f, "]"),
            TokenTipo::Coma => write!(f, ","),
            TokenTipo::Punto => write!(f, "."),
            TokenTipo::DosPuntos => write!(f, ":"),
            TokenTipo::PuntoComa => write!(f, ";"),
            TokenTipo::Interrogacion => write!(f, "?"),
            TokenTipo::Igual => write!(f, "="),
            TokenTipo::Mas => write!(f, "+"),
            TokenTipo::Menos => write!(f, "-"),
            TokenTipo::Por => write!(f, "*"),
            TokenTipo::Dividido => write!(f, "/"),
            TokenTipo::Porcentaje => write!(f, "%"),
            TokenTipo::MasIgual => write!(f, "+="),
            TokenTipo::MenosIgual => write!(f, "-="),
            TokenTipo::PorIgual => write!(f, "*="),
            TokenTipo::DivididoIgual => write!(f, "/="),
            TokenTipo::PorcentajeIgual => write!(f, "%="),
            TokenTipo::Mayor => write!(f, ">"),
            TokenTipo::Menor => write!(f, "<"),
            TokenTipo::MayorIgual => write!(f, ">="),
            TokenTipo::MenorIgual => write!(f, "<="),
            TokenTipo::IgualIgual => write!(f, "=="),
            TokenTipo::Diferente => write!(f, "!="),
            TokenTipo::Y => write!(f, "&&"),
            TokenTipo::O => write!(f, "||"),
            TokenTipo::Pipe => write!(f, "|"),
            TokenTipo::No => write!(f, "!"),
            TokenTipo::Identificador(id) => write!(f, "identificador('{}')", id),
            TokenTipo::Numero(n) => write!(f, "numero({})", n),
            TokenTipo::Decimal { valor, .. } => write!(f, "decimal({})", valor),
            TokenTipo::LiteralExacto(coeff, scale) => {
                write!(f, "LiteralExacto({}, {})", coeff, scale)
            }
            TokenTipo::Texto(s) => write!(f, "texto(\"{}\")", s),
            TokenTipo::Caracter(c) => write!(f, "'{}'", c),
            TokenTipo::DocComment(s) => write!(f, "///{}", s),
            TokenTipo::EOF => write!(f, "EOF"),
            TokenTipo::Error(c) => write!(f, "error('{}')", c),
        }
    }
}

/// Un token con su tipo, lexema, línea y columna
#[derive(Debug, Clone)]
pub struct Token {
    pub kind: TokenTipo,
    pub linea: usize,
    pub columna: usize,
    /// Rango de bytes en el archivo (se completa en `Lexer::tokenize`).
    pub span: Option<forja_span::Span>,
}

impl Token {
    pub fn nuevo(kind: TokenTipo, linea: usize, columna: usize) -> Self {
        Token {
            kind,
            linea,
            columna,
            span: None,
        }
    }
}

impl fmt::Display for Token {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "Token({}, línea: {}, col: {})",
            self.kind, self.linea, self.columna
        )
    }
}
