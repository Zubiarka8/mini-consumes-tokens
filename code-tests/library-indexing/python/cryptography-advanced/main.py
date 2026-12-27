from vault.store import Vault

if __name__ == "__main__":
    vault = Vault("correct horse battery staple")
    sealed = vault.seal("db", "s3cret")
    print(vault.open(vault.rotate(sealed)))
