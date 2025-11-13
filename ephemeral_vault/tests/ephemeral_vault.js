const anchor = require("@coral-xyz/anchor");

describe("ephemeral_vault", () => {
  const provider = anchor.AnchorProvider.env();
  anchor.setProvider(provider);
  const program = anchor.workspace.EphemeralVault;
  const systemProgram = anchor.web3.SystemProgram.programId;

  let vaultPda, delegationPda;
  const delegateWallet = anchor.web3.Keypair.generate();

  // 1️⃣ Create Vault
  it("Creates an Ephemeral Vault successfully!", async () => {
    [vaultPda] = anchor.web3.PublicKey.findProgramAddressSync(
      [Buffer.from("vault"), provider.wallet.publicKey.toBuffer()],
      program.programId
    );

    const tx = await program.methods
      .createEphemeralVault(new anchor.BN(1_000_000_000)) // 1 SOL
      .accounts({
        user: provider.wallet.publicKey,
        vault: vaultPda,
        systemProgram,
      })
      .rpc();

    console.log("✅ Vault Created!", vaultPda.toBase58());
  });

  // 2️⃣ Approve Delegate
  it("Approves a Delegate Wallet!", async () => {
    [delegationPda] = anchor.web3.PublicKey.findProgramAddressSync(
      [Buffer.from("delegation"), vaultPda.toBuffer()],
      program.programId
    );

    const tx = await program.methods
      .approveDelegate()
      .accounts({
        user: provider.wallet.publicKey,
        delegate: delegateWallet.publicKey,
        vault: vaultPda,
        delegation: delegationPda,
        systemProgram,
      })
      .rpc();

    console.log("✅ Delegate Approved!", delegationPda.toBase58());
  });

  // 3️⃣ Auto Deposit
  it("Performs an Auto Deposit for Trade!", async () => {
    const tx = await program.methods
      .autoDepositForTrade(new anchor.BN(200_000_000)) // 0.2 SOL
      .accounts({
        user: provider.wallet.publicKey,
        vault: vaultPda,
        systemProgram,
      })
      .rpc();

    console.log("✅ Auto Deposit Successful!", tx);
  });

  // 4️⃣ Execute Trade
  it("Executes a Trade as Delegate!", async () => {
    await provider.connection.requestAirdrop(delegateWallet.publicKey, 1_000_000_000);

    const tx = await program.methods
      .executeTrade(new anchor.BN(100_000_000)) // 0.1 SOL trade
      .accounts({
        delegate: delegateWallet.publicKey,
        vault: vaultPda,
        delegation: delegationPda,
      })
      .signers([delegateWallet])
      .rpc();

    console.log("✅ Trade Executed by Delegate!", tx);
  });

  // 5️⃣ Deactivate Vault
  it("Deactivates the Vault!", async () => {
    const tx = await program.methods
      .deactivateVault()
      .accounts({
        user: provider.wallet.publicKey,
        vault: vaultPda,
      })
      .rpc();

    console.log("✅ Vault Deactivated!", tx);
  });

  // 6️⃣ Withdraw Funds (LAST)
  it("Withdraws remaining funds safely after deactivation!", async () => {
    const tx = await program.methods
      .autoWithdrawUnusedFunds()
      .accounts({
        user: provider.wallet.publicKey,
        vault: vaultPda,
      })
      .rpc();

    console.log("✅ Final Withdraw Successful!", tx);
  });
});
