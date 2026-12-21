# credits-solana

Programa de Solana escrito en Anchor que guarda un **saldo de créditos prepagados para cada usuario**. Es la semana 2 del Solana Developer Bootcamp de Encode Club.

El usuario paga una vez y recibe créditos que gasta poco a poco, en lugar de pagar en cada consulta. Lo usa mi [calculadora de tokenización inmobiliaria](https://github.com/FerGlez20/calculadora-x402): una recarga de $0.10 USDC por x402 se convierte en 10 créditos guardados en Solana.

Solo usa devnet y dinero de prueba.

## En devnet

| | Dirección |
|---|---|
| Programa | [`Ex6Mq1iAujeEiDkCBZpXyU2FVhJnNwWC9FhYoRTfbT1X`](https://explorer.solana.com/address/Ex6Mq1iAujeEiDkCBZpXyU2FVhJnNwWC9FhYoRTfbT1X?cluster=devnet) |
| Caja de créditos de un usuario de prueba | [`J2iRhvWQAt1pd68mgHsWxKXFRo6yyxFzeSfWKU1pbVkR`](https://explorer.solana.com/address/J2iRhvWQAt1pd68mgHsWxKXFRo6yyxFzeSfWKU1pbVkR?cluster=devnet) |

## Cómo funciona

Cada usuario tiene una cuenta `Credits` con su dueño (`owner`) y su saldo (`balance`). Esa cuenta vive en una **PDA**, una dirección calculada así:

```
dirección = programa + "credits" + wallet del usuario
```

Con los mismos datos siempre sale la misma dirección, así que la app encuentra el saldo de cualquier usuario sin base de datos. Como nadie tiene la llave privada de una PDA y su owner es este programa, solo el programa puede cambiar el saldo.

| Instrucción | Quién la firma | Qué hace |
|---|---|---|
| `top_up(amount)` | El servidor (`ADMIN`) | Crea la cuenta si no existe y suma créditos |
| `spend()` | El dueño de los créditos | Resta un crédito |

`ADMIN` es la wallet del servidor de la calculadora. Las recargas se cobran por x402 y luego el servidor las firma, así que nadie puede regalarse créditos.

## Reglas de seguridad

| Regla en el código | Qué evita |
|---|---|
| `seeds = [b"credits", wallet]`, `bump` | Que alguien pase una cuenta que no es la PDA de ese usuario |
| `address = ADMIN` + `Signer` | Que alguien que no sea el servidor recargue créditos |
| `has_one = owner` + `Signer` | Que alguien gaste los créditos de otra persona |
| `checked_add` | Que el saldo se desborde |
| `require!(balance > 0)` | Gastar con saldo cero |

## Pruebas

Las pruebas usan [LiteSVM](https://github.com/LiteSVM/litesvm), una red de Solana simulada dentro de la prueba. Cuatro intentan atacar el programa y deben fallar; una comprueba el uso normal.

| Prueba | Resultado esperado |
|---|---|
| `recarga_10_gasta_3_quedan_7` | El saldo queda en 7 |
| `no_puede_gastar_creditos_ajenos` | Rechazada (`ConstraintSeeds`) y el saldo ajeno no cambia |
| `no_puede_gastar_con_saldo_cero` | Rechazada (`NoCredits`) |
| `no_puede_recargar_sin_la_llave_del_admin` | Rechazada (`ConstraintAddress`) y no se crea la cuenta |
| `no_puede_desbordar_el_saldo` | Rechazada (`Overflow`) |

Comprobé que las pruebas detectan fallas: al quitar `address = ADMIN` o el `require!`, la prueba correspondiente falla.

Para correrlas hace falta la llave privada del `ADMIN` en base58, en una variable de entorno. Nunca se guarda en el repositorio:

```bash
export ADMIN_KEY=<llave del ADMIN en base58>
anchor test
```

## Versiones

- Anchor 1.2.2, que compila en **SBPF v3**. Devnet ya no acepta publicar programas en v0, v1 ni v2.
- Solana CLI 4.1.2
- Rust 1.100.1 (fijado en `rust-toolchain.toml`)
- LiteSVM 0.18.4. Las versiones anteriores no cargan programas en v3.

## Comandos

```bash
anchor build                            # compilar
anchor test                             # pruebas (con ADMIN_KEY)
anchor deploy --provider.cluster devnet # publicar en devnet
```

La llave del programa (`target/deploy/credits-keypair.json`) no se sube a GitHub: la carpeta `target` está en `.gitignore`.
