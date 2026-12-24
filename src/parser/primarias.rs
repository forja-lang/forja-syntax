use super::*;

impl Parser {
    /// Parsea el núcleo de una expresión primaria (sin postfijo)
    pub(crate) fn parsear_expresion_primaria_interna(&mut self) -> Result<Expresion, ErrorForja> {
        if self.coincide(TokenTipo::LiteralExacto(0, 0))
            || self.coincide(TokenTipo::LiteralExacto(i128::MIN, 0))
        {
            if let TokenTipo::LiteralExacto(coeff, scale) = self.peek().tipo {
                self.avanzar();
                return Ok(Expresion::LiteralExacto(coeff, scale));
            }
        }

        if self.coincide(TokenTipo::Numero(0)) || self.coincide(TokenTipo::Numero(i64::MIN)) {
            if let TokenTipo::Numero(n) = self.peek().tipo {
                self.avanzar();
                return Ok(Expresion::LiteralNumero(n));
            }
        }

        if self.coincide(TokenTipo::Decimal {
            valor: 0.0,
            coeff: 0,
            escala: 0,
        }) {
            if let TokenTipo::Decimal {
                valor,
                coeff,
                escala,
            } = self.peek().tipo.clone()
            {
                self.avanzar();
                // En un inicializador `Exacto` el literal se toma de los dígitos
                // del fuente: pasar por f64 mete error (0.9 → 0.8999…).
                if self.contexto_exacto {
                    return Ok(Expresion::LiteralExacto(coeff, escala));
                }
                return Ok(Expresion::LiteralDecimal(valor));
            }
        }

        if self.coincide(TokenTipo::Texto(String::new()))
            || self.coincide(TokenTipo::Texto("".to_string()))
        {
            if let TokenTipo::Texto(ref s) = self.peek().tipo {
                let s = s.clone();
                let linea_texto = self.peek().linea;
                self.avanzar();
                // Verificar si este Texto es parte de una interpolación
                // Solo si el siguiente token está en la MISMA línea (si está en otra línea,
                // es una declaración separada, no interpolación).
                if self.hay_interpolacion() && linea_texto == self.peek().linea {
                    return self.parsear_texto_interpolado(s, linea_texto);
                }
                return Ok(Expresion::LiteralTexto(s));
            }
        }

        // Caracter literal: 'A' → valor ASCII como i64
        if self.coincide(TokenTipo::Caracter(' ')) {
            if let TokenTipo::Caracter(c) = self.peek().tipo.clone() {
                self.avanzar();
                return Ok(Expresion::LiteralNumero(c as i64));
            }
        }

        if self.coincide(TokenTipo::Verdadero) {
            self.avanzar();
            return Ok(Expresion::LiteralBooleano(true));
        }

        if self.coincide(TokenTipo::Falso) {
            self.avanzar();
            return Ok(Expresion::LiteralBooleano(false));
        }

        if self.coincide(TokenTipo::Nulo) {
            self.avanzar();
            return Ok(Expresion::LiteralNulo);
        }

        // Closure: func(param) { cuerpo } — función anónima como valor
        if self.coincide(TokenTipo::Funcion) {
            self.avanzar();
            self.esperar(
                TokenTipo::ParenAbrir,
                "Se esperaba '(' después de 'func' en el closure.",
            )?;
            let parametros = self.parsear_parametros()?;
            self.esperar(
                TokenTipo::ParenCerrar,
                "Se esperaba ')' después de los parámetros del closure.",
            )?;
            self.esperar(
                TokenTipo::LlaveAbrir,
                "Se esperaba '{' para el cuerpo del closure.",
            )?;
            let cuerpo = self.parsear_bloque()?;
            return Ok(Expresion::Closure { parametros, cuerpo });
        }

        if self.coincide(TokenTipo::ParenAbrir) {
            self.profundidad_paren += 1;
            if self.profundidad_paren > MAX_ANIDAMIENTO_PAREN {
                self.profundidad_paren -= 1;
                return Err(ErrorForja::con_codigo(
                    ErrorTipo::DemasiadaAnidacion { max: MAX_ANIDAMIENTO_PAREN as u32 },
                    self.peek().linea,
                    self.peek().columna,
                    Span::punto(self.peek().columna),
                    "Demasiados paréntesis anidados",
                    &format!("El parser permite máximo {} niveles de anidamiento de paréntesis para evitar stack overflow. Refactoriza la expresión.",
                        MAX_ANIDAMIENTO_PAREN),
                ));
            }
            self.avanzar();
            let primero = self.parsear_expresion()?;
            self.profundidad_paren -= 1;
            // Si después de la primera expresión hay coma, es una tupla (a, b, ...)
            if self.coincide(TokenTipo::Coma) {
                let mut elementos = vec![primero];
                while self.coincide(TokenTipo::Coma) {
                    self.avanzar();
                    if self.coincide(TokenTipo::ParenCerrar) {
                        break;
                    }
                    elementos.push(self.parsear_expresion()?);
                }
                self.esperar(
                    TokenTipo::ParenCerrar,
                    "Se esperaba ')' para cerrar la tupla.",
                )?;
                return Ok(Expresion::Arreglo(elementos));
            }
            self.esperar(
                TokenTipo::ParenCerrar,
                "Se esperaba ')' para cerrar la expresión.",
            )?;
            return Ok(Expresion::Grupo(Box::new(primero)));
        }

        if self.coincide(TokenTipo::CorcheteAbrir) {
            return self.parsear_arreglo();
        }

        // Mapa literal: {"clave": valor, ...}
        if self.coincide(TokenTipo::LlaveAbrir) {
            return self.parsear_mapa();
        }

        // Identificador, llamada a función, acceso a miembro o instanciación
        if self.coincide(TokenTipo::Identificador(String::new()))
            || self.coincide(TokenTipo::Identificador("".to_string()))
        {
            let nombre = if let TokenTipo::Identificador(ref id) = self.peek().tipo {
                id.clone()
            } else {
                unreachable!()
            };
            let (id_linea, id_columna) = (self.peek().linea, self.peek().columna);
            self.avanzar();

            // Detectar Ok(), Error(), Algo(), Alguno(), Some(), Nada(), Ninguno() como constructores especiales
            if (nombre == "Ok"
                || nombre == "Error"
                || nombre == "Algo"
                || nombre == "Alguno"
                || nombre == "Some"
                || nombre == "Nada"
                || nombre == "Ninguno"
                || nombre == "None")
                && self.coincide(TokenTipo::ParenAbrir)
            {
                self.avanzar(); // consume (
                                // Constructor sin argumentos: Ok(), Error(), Algo(), Alguno(), Nada(), Ninguno(), None()
                if self.coincide(TokenTipo::ParenCerrar) {
                    self.avanzar(); // consume )
                    return match nombre.as_str() {
                        "Ok" => Ok(Expresion::Ok(Box::new(Expresion::LiteralNulo))),
                        "Error" => Ok(Expresion::Error(Box::new(Expresion::LiteralNulo))),
                        "Algo" | "Some" | "Alguno" => {
                            Ok(Expresion::Algo(Box::new(Expresion::LiteralNulo)))
                        }
                        "Nada" | "Ninguno" | "None" => Ok(Expresion::Ninguno),
                        _ => unreachable!(),
                    };
                }
                let arg = self.parsear_expresion()?;
                self.esperar(
                    TokenTipo::ParenCerrar,
                    "Se esperaba ')' después del argumento.",
                )?;
                return match nombre.as_str() {
                    "Ok" => Ok(Expresion::Ok(Box::new(arg))),
                    "Error" => Ok(Expresion::Error(Box::new(arg))),
                    "Algo" | "Some" | "Alguno" => Ok(Expresion::Algo(Box::new(arg))),
                    _ => unreachable!(),
                };
            }

            // Instanciación con BD()
            if nombre == "BD" && self.coincide(TokenTipo::ParenAbrir) {
                self.avanzar();
                let argumentos = self.parsear_argumentos()?;
                self.esperar(
                    TokenTipo::ParenCerrar,
                    "Se esperaba ')' después de los argumentos de BD.",
                )?;
                return Ok(Expresion::LlamadaFuncion {
                    nombre: "BD".to_string(),
                    argumentos,
                });
            }

            // Para identificadores, manejar llamadas y accesos inline
            return self.parsear_llamada_o_acceso(Expresion::Identificador {
                nombre,
                linea: id_linea,
                columna: id_columna,
            });
        }

        if self.coincide(TokenTipo::Nuevo) {
            // nuevo como nombre de variable si NO sigue un Identificador (nombre de clase)
            let es_instanciacion = self.pos + 1 < self.tokens.len()
                && matches!(&self.tokens[self.pos + 1].tipo, TokenTipo::Identificador(_));
            if es_instanciacion {
                return self.parsear_instanciacion();
            }
            let (id_linea, id_columna) = (self.peek().linea, self.peek().columna);
            self.avanzar(); // consume 'nuevo' como identificador
            return self.parsear_llamada_o_acceso(Expresion::Identificador {
                nombre: "nuevo".to_string(),
                linea: id_linea,
                columna: id_columna,
            });
        }

        if self.coincide(TokenTipo::Este) {
            let (id_linea, id_columna) = (self.peek().linea, self.peek().columna);
            self.avanzar();
            let expr = Expresion::Identificador {
                nombre: "self".to_string(),
                linea: id_linea,
                columna: id_columna,
            };
            if self.coincide(TokenTipo::Punto) {
                return self.parsear_acceso_miembro(expr);
            }
            return Ok(expr);
        }

        // leer() function
        if self.coincide(TokenTipo::Leer) {
            self.avanzar();
            self.esperar(TokenTipo::ParenAbrir, "Se esperaba '(' después de 'leer'.")?;
            let argumentos = self.parsear_argumentos()?;
            self.esperar(
                TokenTipo::ParenCerrar,
                "Se esperaba ')' después de los argumentos de 'leer'.",
            )?;
            return Ok(Expresion::LlamadaFuncion {
                nombre: "leer".to_string(),
                argumentos,
            });
        }

        // coincidir (expr) { caso ... }
        if self.coincide(TokenTipo::Coincidir) {
            return self.parsear_coincidir();
        }

        // escribir() function
        if self.coincide(TokenTipo::Escribir) {
            self.avanzar();
            self.esperar(
                TokenTipo::ParenAbrir,
                "Se esperaba '(' después de 'escribir'.",
            )?;
            let argumentos = self.parsear_argumentos()?;
            self.esperar(
                TokenTipo::ParenCerrar,
                "Se esperaba ')' después de los argumentos de 'escribir'.",
            )?;
            return Ok(Expresion::LlamadaFuncion {
                nombre: "escribir".to_string(),
                argumentos,
            });
        }

        // si (cond) { ... } sino { ... } como expresión (layouts condicionales)
        if self.coincide(TokenTipo::Si) {
            return self.parsear_si_expresion();
        }

        // hilo { ... } como expresión
        if self.coincide(TokenTipo::Hilo) {
            self.avanzar();
            self.esperar(TokenTipo::LlaveAbrir, "Se esperaba '{' después de 'hilo'.")?;
            let cuerpo = self.parsear_bloque()?;
            return Ok(Expresion::Hilo { cuerpo });
        }

        // canal() o canal(capacidad) como expresión
        if self.coincide(TokenTipo::Canal) {
            self.avanzar();
            let capacidad = self.parsear_canal_capacidad()?;
            return Ok(Expresion::CanalNuevo(capacidad));
        }

        // `resultado` - valor de retorno en postcondiciones (Design by Contract)
        //
        // Salvo que venga un `.`: ahí es el módulo `std/resultado`
        // (`resultado.es_ok(x)`), que antes era imposible de usar porque el
        // nombre colisionaba con la palabra reservada.
        if self.coincide(TokenTipo::ResultadoKw) {
            let seguido_de_punto = self
                .peek_siguiente()
                .is_some_and(|t| t.tipo == TokenTipo::Punto);
            let (id_linea, id_columna) = (self.peek().linea, self.peek().columna);
            self.avanzar();
            if seguido_de_punto {
                return self.parsear_llamada_o_acceso(Expresion::Identificador {
                    nombre: "resultado".to_string(),
                    linea: id_linea,
                    columna: id_columna,
                });
            }
            return Ok(Expresion::Resultado);
        }

        // `anterior(expr)` - valor anterior en postcondiciones (Design by Contract)
        if self.coincide(TokenTipo::Anterior) {
            self.avanzar();
            self.esperar(
                TokenTipo::ParenAbrir,
                "Se esperaba '(' después de 'anterior'",
            )?;
            let expr = self.parsear_expresion()?;
            self.esperar(
                TokenTipo::ParenCerrar,
                "Se esperaba ')' después de la expresión en 'anterior'",
            )?;
            return Ok(Expresion::Anterior(Box::new(expr)));
        }

        if es_identificador_soft(&self.peek().tipo) {
            let nombre = self.peek().tipo.to_string();
            let (id_linea, id_columna) = (self.peek().linea, self.peek().columna);
            self.avanzar();
            return self.parsear_llamada_o_acceso(Expresion::Identificador {
                nombre,
                linea: id_linea,
                columna: id_columna,
            });
        }

        Err(ErrorForja::con_codigo(
            ErrorTipo::ErrorSintactico,
            self.linea_actual(),
            self.columna_actual(),
            Span::punto(self.columna_actual()),
            &format!("Expresión inesperada: {}", self.peek().tipo),
            "Revisá la sintaxis de la expresión. ¿Falta un operador o un paréntesis?",
        ))
    }

    /// Verifica si el token actual es el inicio de una expresión interpolada.
    /// Solo incluimos tokens que NUNCA pueden seguir legalmente a un string
    /// literal en código Forja normal (ej: Identificador, Numero, ParenAbrir).
    /// Keywords como Escribir, Leer, Nuevo, etc. NO se incluyen porque pueden
    /// iniciar una nueva declaración después de un string literal.
    pub(crate) fn hay_interpolacion(&self) -> bool {
        if self.es_eof() {
            return false;
        }
        // `->` después de un texto es la flecha de un `caso`, no una
        // interpolación: sin esto `caso "hola" -> { … }` rompía el match.
        if matches!(self.peek().tipo, TokenTipo::Menos)
            && self
                .peek_siguiente()
                .map(|t| matches!(t.tipo, TokenTipo::Mayor))
                .unwrap_or(false)
        {
            return false;
        }
        matches!(
            &self.peek().tipo,
            TokenTipo::Identificador(_)
                | TokenTipo::Numero(_)
                | TokenTipo::Decimal { .. }
                | TokenTipo::LiteralExacto(_, _)
                | TokenTipo::Caracter(_)
                | TokenTipo::ParenAbrir
                | TokenTipo::Menos
                | TokenTipo::No
                | TokenTipo::Verdadero
                | TokenTipo::Falso
                | TokenTipo::Nulo
                | TokenTipo::Este
                | TokenTipo::Texto(_)
        )
    }

    /// Parsea un string interpolado, construyendo una cadena de concatenaciones binarias
    /// "Hola ${nombre}" → Suma(LiteralTexto("Hola "), Identificador("nombre"))
    pub(crate) fn parsear_texto_interpolado(
        &mut self,
        primer_fragmento: String,
        linea: usize,
    ) -> Result<Expresion, ErrorForja> {
        let mut expr = Expresion::LiteralTexto(primer_fragmento);

        loop {
            // Parsear la expresión interpolada completa (con operadores: +, -, ==, etc.)
            // Usamos parsear_expresion() en lugar de parsear_expresion_primaria() para
            // soportar expresiones como ${a + b}, ${i + 1}, ${p1 == p2}, ${fn(arg)}, etc.
            let expr_interp = self.parsear_expresion()?;
            expr = Expresion::Binaria {
                izquierda: Box::new(expr),
                operador: Operador::Suma,
                derecha: Box::new(expr_interp),
            };

            // Si el siguiente token es otro Texto, concatenarlo también
            if self.coincide(TokenTipo::Texto(String::new())) {
                if let TokenTipo::Texto(ref s) = self.peek().tipo {
                    let s = s.clone();
                    self.avanzar();
                    expr = Expresion::Binaria {
                        izquierda: Box::new(expr),
                        operador: Operador::Suma,
                        derecha: Box::new(Expresion::LiteralTexto(s)),
                    };
                }
                // Si después del Texto hay más interpolación, continuar.
                // Si no, hemos terminado.
                //
                // La continuación tiene que seguir en la misma línea: el lexer
                // deja un `Texto` final (posiblemente vacío) al cerrar el string,
                // y sin este corte el siguiente identificador de la línea
                // siguiente se tomaba como otra interpolación y se fusionaba con
                // la sentencia de abajo (`a = "x=${b}"` + `c = 1` → `… + c = 1`).
                if !self.hay_interpolacion() || self.peek().linea != linea {
                    break;
                }
            } else {
                break;
            }
        }

        Ok(expr)
    }

    /// Parsea postfijo: .miembro, .metodo(), (args), [índice], ? (Try)
    pub(crate) fn parsear_postfijo(&mut self, expr: Expresion) -> Result<Expresion, ErrorForja> {
        let mut expr = expr;
        loop {
            // `..` y `::` se lexean como dos tokens (`.`/`:` repetidos). Se
            // reconocen acá para dar un error claro en vez de "Se esperaba ')'".
            if self.coincide(TokenTipo::Punto)
                && self.peek_en(1).is_some_and(|t| t.tipo == TokenTipo::Punto)
            {
                return Err(ErrorForja::con_codigo(
                    ErrorTipo::ErrorSintactico,
                    self.linea_actual(),
                    self.columna_actual(),
                    Span::punto(self.columna_actual()),
                    "El operador de rango `..` no está implementado.",
                    "Usá arreglos explícitos (`[1, 2, 3]`) o la función `rango(inicio, fin, paso)` de `std/colecciones`.",
                ));
            }
            if self.coincide(TokenTipo::DosPuntos)
                && self
                    .peek_en(1)
                    .is_some_and(|t| t.tipo == TokenTipo::DosPuntos)
            {
                return Err(ErrorForja::con_codigo(
                    ErrorTipo::ErrorSintactico,
                    self.linea_actual(),
                    self.columna_actual(),
                    Span::punto(self.columna_actual()),
                    "El operador `::` no está implementado.",
                    "Importá el módulo y usá el separador `.` (`importar \"std/io\"` y `io.leer_linea()`).",
                ));
            }
            if self.coincide(TokenTipo::Punto) {
                expr = self.parsear_acceso_miembro(expr)?;
            } else if self.coincide(TokenTipo::ParenAbrir) {
                self.avanzar();
                let argumentos = self.parsear_argumentos()?;
                self.esperar(
                    TokenTipo::ParenCerrar,
                    "Se esperaba ')' después de los argumentos.",
                )?;
                if let Expresion::Identificador { nombre, .. } = expr {
                    expr = Expresion::LlamadaFuncion { nombre, argumentos };
                } else {
                    // El callee no es un nombre: `m["k"](args)`, `fs[i](args)`.
                    // Hay que conservarlo; la llamada es indirecta.
                    expr = Expresion::Invocar {
                        destinatario: Box::new(expr),
                        argumentos,
                    };
                }
            } else if self.coincide(TokenTipo::CorcheteAbrir) {
                expr = self.parsear_index(expr)?;
            } else if self.coincide(TokenTipo::Interrogacion) && !self.hay_dos_puntos_adelante() {
                self.avanzar(); // consumir ? (operador postfix Try)
                expr = Expresion::Try(Box::new(expr));
            } else {
                break;
            }
        }
        Ok(expr)
    }

    /// Verifica si hay un ':' adelante en el mismo nivel sintáctico para distinguir ternario de Try
    pub(crate) fn hay_dos_puntos_adelante(&self) -> bool {
        let mut idx = self.pos + 1;
        let mut depth_paren = 0;
        let mut depth_corchete = 0;
        let mut depth_llave = 0;
        while idx < self.tokens.len() {
            match &self.tokens[idx].tipo {
                TokenTipo::PuntoComa | TokenTipo::EOF => break,
                TokenTipo::DosPuntos
                    if depth_paren == 0 && depth_corchete == 0 && depth_llave == 0 =>
                {
                    return true;
                }
                TokenTipo::ParenAbrir => depth_paren += 1,
                TokenTipo::ParenCerrar => {
                    if depth_paren == 0 {
                        break;
                    }
                    depth_paren -= 1;
                }
                TokenTipo::CorcheteAbrir => depth_corchete += 1,
                TokenTipo::CorcheteCerrar => {
                    if depth_corchete == 0 {
                        break;
                    }
                    depth_corchete -= 1;
                }
                TokenTipo::LlaveAbrir => depth_llave += 1,
                TokenTipo::LlaveCerrar => {
                    if depth_llave == 0 {
                        break;
                    }
                    depth_llave -= 1;
                }
                TokenTipo::Coma if depth_paren == 0 && depth_corchete == 0 && depth_llave == 0 => {
                    break;
                }
                _ => {}
            }
            idx += 1;
        }
        false
    }

    /// Parsea acceso por índice: expr[índice]
    pub(crate) fn parsear_index(&mut self, objeto: Expresion) -> Result<Expresion, ErrorForja> {
        self.avanzar(); // consume [
        let indice = self.parsear_expresion()?;
        self.esperar(
            TokenTipo::CorcheteCerrar,
            "Se esperaba ']' después del índice.",
        )?;
        Ok(Expresion::Index {
            objeto: Box::new(objeto),
            indice: Box::new(indice),
        })
    }

    /// Parsea una llamada a función o acceso a miembro después de un identificador
    pub(crate) fn parsear_llamada_o_acceso(
        &mut self,
        expr: Expresion,
    ) -> Result<Expresion, ErrorForja> {
        // Saltar parámetros genéricos <Tipo> en llamadas a función: ninguno<Entero>()
        // Verificar si < va seguido de un identificador tipo y >
        if self.coincide(TokenTipo::Menor) && self.pos + 3 < self.tokens.len() {
            let puede_ser_generico =
                matches!(&self.tokens[self.pos + 1].tipo, TokenTipo::Identificador(_))
                    && matches!(&self.tokens[self.pos + 2].tipo, TokenTipo::Mayor);
            if puede_ser_generico {
                self.avanzar(); // consumir <
                self.avanzar(); // consumir Tipo
                self.avanzar(); // consumir >
            }
        }

        if self.coincide(TokenTipo::ParenAbrir) {
            self.avanzar();
            let argumentos = self.parsear_argumentos()?;
            self.esperar(
                TokenTipo::ParenCerrar,
                "Se esperaba ')' después de los argumentos.",
            )?;

            if let Expresion::Identificador { nombre, .. } = expr {
                return Ok(Expresion::LlamadaFuncion { nombre, argumentos });
            }

            // Si es un acceso a miembro antes de los paréntesis, construimos una llamada a método
            // ej: objeto.metodo(args) -> ya se manejó en parsear_acceso_miembro
            return Ok(Expresion::Invocar {
                destinatario: Box::new(expr),
                argumentos,
            });
        }

        if self.coincide(TokenTipo::Punto) {
            return self.parsear_acceso_miembro(expr);
        }

        Ok(expr)
    }

    /// Parsea acceso a miembro: expr.miembro [()] [.miembro...]
    pub(crate) fn parsear_acceso_miembro(
        &mut self,
        objeto: Expresion,
    ) -> Result<Expresion, ErrorForja> {
        self.avanzar(); // consume '.'
        let miembro =
            self.esperar_identificador("Se esperaba un nombre de miembro después de '.'.")?;

        // Si sigue (, es llamada a método
        if self.coincide(TokenTipo::ParenAbrir) {
            self.avanzar();
            let argumentos = self.parsear_argumentos()?;
            self.esperar(
                TokenTipo::ParenCerrar,
                "Se esperaba ')' después de los argumentos.",
            )?;

            // Preservar el objeto, método y argumentos en LlamadaMetodo
            return Ok(Expresion::LlamadaMetodo {
                objeto: Box::new(objeto),
                metodo: miembro,
                argumentos,
            });
        }

        let expr = Expresion::AccesoMiembro {
            objeto: Box::new(objeto),
            miembro,
        };

        // Puede haber acceso encadenado (obj.campo.subcampo)
        if self.coincide(TokenTipo::Punto) {
            return self.parsear_acceso_miembro(expr);
        }

        Ok(expr)
    }

    /// nuevo <Clase>(<argumentos>)  o  nuevo Clase<Tipo>(<argumentos>)
    pub(crate) fn parsear_instanciacion(&mut self) -> Result<Expresion, ErrorForja> {
        self.avanzar(); // consume 'nuevo'

        let clase =
            self.esperar_identificador("Se esperaba un nombre de clase después de 'nuevo'.")?;

        // Consumir opcionalmente parámetros genéricos: <Tipo, ...>
        if self.coincide(TokenTipo::Menor) {
            self.avanzar(); // consumir <
            let mut depth = 1;
            while depth > 0 && !self.es_eof() {
                match self.peek().tipo {
                    TokenTipo::Mayor => {
                        self.avanzar();
                        depth -= 1;
                    }
                    TokenTipo::Menor => {
                        self.avanzar();
                        depth += 1;
                    }
                    _ => {
                        self.avanzar();
                    }
                }
            }
        }

        if self.coincide(TokenTipo::LlaveAbrir) {
            self.avanzar(); // consume '{'
            let mut pares = Vec::new();
            if !self.coincide(TokenTipo::LlaveCerrar) {
                loop {
                    let campo = self.esperar_identificador("Se esperaba nombre de campo")?;
                    self.esperar(TokenTipo::DosPuntos, "Se esperaba ':' después del campo")?;
                    let val = self.parsear_expresion()?;
                    pares.push((Expresion::LiteralTexto(campo), val));
                    if self.coincide(TokenTipo::Coma) {
                        self.avanzar();
                        if self.coincide(TokenTipo::LlaveCerrar) {
                            break;
                        }
                    } else {
                        break;
                    }
                }
            }
            self.esperar(
                TokenTipo::LlaveCerrar,
                "Se esperaba '}' al cerrar struct-literal",
            )?;
            return Ok(Expresion::Instanciacion {
                clase,
                argumentos: vec![Expresion::Mapa(pares)],
            });
        }

        // `nuevo Auto` sin paréntesis = constructor sin argumentos.
        if !self.coincide(TokenTipo::ParenAbrir) {
            return Ok(Expresion::Instanciacion {
                clase,
                argumentos: Vec::new(),
            });
        }
        self.avanzar(); // consume '('
        let argumentos = self.parsear_argumentos()?;
        self.esperar(
            TokenTipo::ParenCerrar,
            "Se esperaba ')' después de los argumentos.",
        )?;

        Ok(Expresion::Instanciacion { clase, argumentos })
    }

    /// Arreglo: [<expr>, <expr>, ...]
    pub(crate) fn parsear_arreglo(&mut self) -> Result<Expresion, ErrorForja> {
        self.avanzar(); // consume '['
        let mut elementos = Vec::new();

        if !self.coincide(TokenTipo::CorcheteCerrar) {
            loop {
                elementos.push(self.parsear_expresion()?);
                if self.coincide(TokenTipo::Coma) {
                    self.avanzar();
                    if self.coincide(TokenTipo::CorcheteCerrar) {
                        break;
                    }
                } else {
                    break;
                }
            }
        }

        self.esperar(
            TokenTipo::CorcheteCerrar,
            "Se esperaba ']' para cerrar el arreglo.",
        )?;
        Ok(Expresion::Arreglo(elementos))
    }

    /// Mapa literal: {"clave": valor, ...} o {clave = valor, ...} (estilo Lua)
    pub(crate) fn parsear_mapa(&mut self) -> Result<Expresion, ErrorForja> {
        self.avanzar(); // consume '{'
        let mut pares = Vec::new();

        if !self.coincide(TokenTipo::LlaveCerrar) {
            loop {
                // {clave = valor} (estilo Lua) o {clave: valor}: si el primer
                // token es un identificador y lo sigue '=' o ':', la clave es
                // el texto de ese identificador.
                let clave_sin_comillas = matches!(self.peek().tipo, TokenTipo::Identificador(_))
                    && {
                        let saved = self.pos;
                        self.avanzar();
                        let es_separador =
                            self.coincide(TokenTipo::Igual) || self.coincide(TokenTipo::DosPuntos);
                        self.pos = saved; // restaurar
                        es_separador
                    };

                if clave_sin_comillas {
                    self.avanzar(); // consumir identificador
                    let nombre =
                        if let TokenTipo::Identificador(n) = &self.tokens[self.pos - 1].tipo {
                            n.clone()
                        } else {
                            String::new()
                        };
                    self.avanzar(); // consumir '=' o ':'
                    let valor = self.parsear_expresion()?;
                    pares.push((Expresion::LiteralTexto(nombre), valor));
                } else {
                    // Sintaxis normal: {"clave": valor} o {expresion: valor}
                    let clave = self.parsear_expresion()?;
                    self.esperar(
                        TokenTipo::DosPuntos,
                        "Se esperaba ':' o '=' después de la clave del mapa.",
                    )?;
                    let valor = self.parsear_expresion()?;
                    pares.push((clave, valor));
                }

                if self.coincide(TokenTipo::Coma) {
                    self.avanzar();
                    if self.coincide(TokenTipo::LlaveCerrar) {
                        break;
                    }
                } else {
                    break;
                }
            }
        }

        self.esperar(
            TokenTipo::LlaveCerrar,
            "Se esperaba '}' para cerrar el mapa.",
        )?;
        Ok(Expresion::Mapa(pares))
    }

    /// Parsea la lista de argumentos: <expr> [, <expr>]*
    pub(crate) fn parsear_argumentos(&mut self) -> Result<Vec<Expresion>, ErrorForja> {
        let mut argumentos = Vec::new();

        if self.coincide(TokenTipo::ParenCerrar) {
            return Ok(argumentos);
        }

        loop {
            argumentos.push(self.parsear_expresion()?);
            if self.coincide(TokenTipo::Coma) {
                self.avanzar();
                if self.coincide(TokenTipo::ParenCerrar) {
                    break;
                }
            } else {
                break;
            }
        }

        Ok(argumentos)
    }
}

/// Palabras clave que también valen como identificadores (soft keywords: son
/// keywords solo en contextos específicos).
///
/// Es la **única** lista: `es_inicio_expresion` la consulta para decidir si
/// `retornar` lleva valor. Antes eran dos listas y la de `retornar` no incluía
/// `tiempo`, así que `retornar tiempo` se partía en `retornar` + una sentencia
/// suelta y la función devolvía nulo (le pasaba a los ejemplos con una variable
/// llamada `tiempo`).
pub(super) fn es_identificador_soft(tipo: &TokenTipo) -> bool {
    matches!(
        tipo,
        TokenTipo::Otro
            | TokenTipo::Tiempo
            | TokenTipo::Implementa
            | TokenTipo::Donde
            | TokenTipo::Para
            | TokenTipo::Caso
            | TokenTipo::Seleccionar
            | TokenTipo::Retornar
            | TokenTipo::Importar
            | TokenTipo::Hilo
            | TokenTipo::Canal
            | TokenTipo::Tipo
            | TokenTipo::Funcion
            | TokenTipo::Clase
            | TokenTipo::Rasgo
            | TokenTipo::Externo
            | TokenTipo::Prestado
            | TokenTipo::Constructor
            | TokenTipo::Coincidir
            | TokenTipo::Repetir
            | TokenTipo::Mientras
            | TokenTipo::Variable
            | TokenTipo::Constante
            | TokenTipo::Nuevo
            | TokenTipo::Nulo
            | TokenTipo::Verdadero
            | TokenTipo::Falso
            | TokenTipo::Este
            | TokenTipo::Escribir
            | TokenTipo::Leer
            | TokenTipo::BD
            | TokenTipo::Enviar
            | TokenTipo::Recibir
            | TokenTipo::Unir
    )
}
