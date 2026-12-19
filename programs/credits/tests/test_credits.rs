// Pruebas del programa de créditos con LiteSVM (una mini red de Solana).
// Antes de correrlas: export ADMIN_KEY=<llave del vendedor en base58>

use {
    anchor_lang::{
        prelude::Pubkey,
        solana_program::{instruction::Instruction, system_program},
        AccountDeserialize, InstructionData, ToAccountMetas,
    },
    litesvm::LiteSVM,
    solana_keypair::Keypair,
    solana_message::{Message, VersionedMessage},
    solana_signer::Signer,
    solana_transaction::versioned::VersionedTransaction,
};

// Códigos de error que esperamos ver
const NO_CREDITS: u32 = 6000; // CreditsError::NoCredits
const OVERFLOW: u32 = 6001; // CreditsError::Overflow
const CONSTRAINT_SEEDS: u32 = 2006; // la caja no es la PDA de quien firma
const CONSTRAINT_ADDRESS: u32 = 2012; // quien recarga no es ADMIN

// ---------- utilidades ----------

struct Red {
    svm: LiteSVM,
    admin: Keypair,
}

fn nueva_red() -> Red {
    let llave = std::env::var("ADMIN_KEY")
        .expect("Falta ADMIN_KEY: exporta la llave del vendedor antes de anchor test");
    let admin = Keypair::from_base58_string(llave.trim());
    assert_eq!(admin.pubkey(), credits::ADMIN, "ADMIN_KEY no corresponde a ADMIN en lib.rs");

    let mut svm = LiteSVM::new();
    let programa = include_bytes!(concat!(env!("CARGO_TARGET_TMPDIR"), "/../deploy/credits.so"));
    svm.add_program(credits::id(), programa).unwrap();
    svm.airdrop(&admin.pubkey(), 1_000_000_000).unwrap();
    Red { svm, admin }
}

fn usuario(red: &mut Red) -> Keypair {
    let k = Keypair::new();
    red.svm.airdrop(&k.pubkey(), 1_000_000_000).unwrap();
    k
}

// La fórmula de la PDA: "credits" + wallet del usuario
fn pda(wallet: &Pubkey) -> Pubkey {
    Pubkey::find_program_address(&[b"credits", wallet.as_ref()], &credits::id()).0
}

// Envía una instrucción firmada; devuelve el código de error si falla
fn enviar(red: &mut Red, ix: Instruction, firmante: &Keypair) -> Result<(), u32> {
    let msg = Message::new_with_blockhash(&[ix], Some(&firmante.pubkey()), &red.svm.latest_blockhash());
    let tx = VersionedTransaction::try_new(VersionedMessage::Legacy(msg), &[firmante]).unwrap();
    let r = red.svm.send_transaction(tx);
    red.svm.expire_blockhash(); // permite repetir la misma orden
    r.map(|_| ()).map_err(|e| match e.err {
        solana_transaction_error::TransactionError::InstructionError(
            _,
            solana_instruction_error::InstructionError::Custom(c),
        ) => c,
        otro => panic!("error inesperado: {otro:?}"),
    })
}

fn top_up(red: &mut Red, user: &Pubkey, admin: &Keypair, amount: u64) -> Result<(), u32> {
    let ix = Instruction::new_with_bytes(
        credits::id(),
        &credits::instruction::TopUp { amount }.data(),
        credits::accounts::TopUp {
            credits: pda(user),
            user: *user,
            admin: admin.pubkey(),
            system_program: system_program::ID,
        }
        .to_account_metas(None),
    );
    enviar(red, ix, admin)
}

fn spend(red: &mut Red, caja: Pubkey, owner: &Keypair) -> Result<(), u32> {
    let ix = Instruction::new_with_bytes(
        credits::id(),
        &credits::instruction::Spend {}.data(),
        credits::accounts::Spend { credits: caja, owner: owner.pubkey() }.to_account_metas(None),
    );
    enviar(red, ix, owner)
}

fn saldo(red: &Red, wallet: &Pubkey) -> u64 {
    let cuenta = red.svm.get_account(&pda(wallet)).expect("no existe la caja de créditos");
    let c = credits::Credits::try_deserialize(&mut &cuenta.data[..]).unwrap();
    assert_eq!(c.owner, *wallet);
    c.balance
}

// ---------- camino feliz ----------

#[test]
fn recarga_10_gasta_3_quedan_7() {
    let mut red = nueva_red();
    let alice = usuario(&mut red);
    let admin = red.admin.insecure_clone();

    top_up(&mut red, &alice.pubkey(), &admin, 10).unwrap();
    for _ in 0..3 {
        spend(&mut red, pda(&alice.pubkey()), &alice).unwrap();
    }
    assert_eq!(saldo(&red, &alice.pubkey()), 7);
}

// ---------- ataques: todos deben fallar ----------

#[test]
fn no_puede_gastar_creditos_ajenos() {
    let mut red = nueva_red();
    let alice = usuario(&mut red);
    let mallory = usuario(&mut red);
    let admin = red.admin.insecure_clone();
    top_up(&mut red, &alice.pubkey(), &admin, 5).unwrap();

    // Mallory firma, pero apunta a la caja de Alice
    assert_eq!(spend(&mut red, pda(&alice.pubkey()), &mallory), Err(CONSTRAINT_SEEDS));
    assert_eq!(saldo(&red, &alice.pubkey()), 5, "el saldo de Alice no debe cambiar");
}

#[test]
fn no_puede_gastar_con_saldo_cero() {
    let mut red = nueva_red();
    let alice = usuario(&mut red);
    let admin = red.admin.insecure_clone();
    top_up(&mut red, &alice.pubkey(), &admin, 1).unwrap();

    spend(&mut red, pda(&alice.pubkey()), &alice).unwrap();
    assert_eq!(spend(&mut red, pda(&alice.pubkey()), &alice), Err(NO_CREDITS));
    assert_eq!(saldo(&red, &alice.pubkey()), 0);
}

#[test]
fn no_puede_recargar_sin_la_llave_del_admin() {
    let mut red = nueva_red();
    let mallory = usuario(&mut red);

    // Mallory intenta regalarse créditos firmando como "admin"
    assert_eq!(top_up(&mut red, &mallory.pubkey(), &mallory, 1_000), Err(CONSTRAINT_ADDRESS));
    assert!(red.svm.get_account(&pda(&mallory.pubkey())).is_none(), "no debe crearse la caja");
}

#[test]
fn no_puede_desbordar_el_saldo() {
    let mut red = nueva_red();
    let alice = usuario(&mut red);
    let admin = red.admin.insecure_clone();

    top_up(&mut red, &alice.pubkey(), &admin, u64::MAX).unwrap();
    assert_eq!(top_up(&mut red, &alice.pubkey(), &admin, 1), Err(OVERFLOW));
    assert_eq!(saldo(&red, &alice.pubkey()), u64::MAX);
}
