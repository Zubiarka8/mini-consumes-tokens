int usedHelper(int x) {
  return sameFileHelper(x) + 1;
}

int sameFileHelper(int x) {
  return x * 2;
}

int globalUnused() {
  return 0;
}

class Account {
  int balance;

  Account(this.balance);

  void deposit(int amount) {
    balance += amount;
  }
}

class LegacyExporter {
  int export(List<int> rows) {
    return rows.length;
  }
}
