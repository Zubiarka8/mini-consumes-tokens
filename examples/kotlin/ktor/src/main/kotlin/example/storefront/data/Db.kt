package example.storefront.data

import java.sql.Connection
import java.sql.DriverManager
import java.sql.PreparedStatement
import java.sql.ResultSet
import java.util.concurrent.locks.ReentrantLock
import kotlin.concurrent.withLock

/** A rule the caller broke; [field] names the form field at fault, if any. */
class StoreException(message: String, val field: String? = null) : RuntimeException(message)

/**
 * One SQLite connection behind one process-wide lock. SQLite has no row locks, so every read and
 * write takes the lock and a multi-row change runs inside [tx]: stock, coupons and carts are never
 * decided on stale data. A server database would use SELECT ... FOR UPDATE in a fixed id order.
 */
class Db(url: String) {
    private val conn: Connection = DriverManager.getConnection(url)
    private val lock = ReentrantLock()

    init {
        conn.createStatement().use { it.execute("PRAGMA foreign_keys = ON") }
        migrate()
    }

    fun <T> read(sql: String, vararg args: Any?, map: (ResultSet) -> T): List<T> = lock.withLock {
        conn.prepareStatement(sql).use { ps ->
            bind(ps, args)
            ps.executeQuery().use { rs -> buildList { while (rs.next()) add(map(rs)) } }
        }
    }

    fun <T> one(sql: String, vararg args: Any?, map: (ResultSet) -> T): T? = read(sql, *args, map = map).firstOrNull()

    /** Runs an INSERT, UPDATE or DELETE and returns the number of changed rows. */
    fun update(sql: String, vararg args: Any?): Int = lock.withLock {
        conn.prepareStatement(sql).use { ps -> bind(ps, args); ps.executeUpdate() }
    }

    fun insert(sql: String, vararg args: Any?): Int = lock.withLock {
        update(sql, *args)
        one("SELECT last_insert_rowid()") { it.getInt(1) }!!
    }

    /** All-or-nothing; a nested call joins the open transaction. */
    fun <T> tx(block: () -> T): T = lock.withLock {
        if (!conn.autoCommit) return@withLock block()
        conn.autoCommit = false
        try {
            block().also { conn.commit() }
        } catch (t: Throwable) {
            conn.rollback()
            throw t
        } finally {
            conn.autoCommit = true
        }
    }

    private fun bind(ps: PreparedStatement, args: Array<out Any?>) {
        args.forEachIndexed { i, a ->
            when (a) {
                is Boolean -> ps.setInt(i + 1, if (a) 1 else 0)
                else -> ps.setObject(i + 1, a)
            }
        }
    }

    /** Applies each `db/migration/V*.sql` resource once, recorded in SchemaMigrations. */
    private fun migrate() {
        conn.createStatement().use { it.execute("CREATE TABLE IF NOT EXISTS SchemaMigrations (Name TEXT PRIMARY KEY)") }
        for (name in MIGRATIONS) {
            if (one("SELECT 1 FROM SchemaMigrations WHERE Name = ?", name) { 1 } != null) continue
            val script = Db::class.java.getResource("/db/migration/$name")!!.readText()
            // Rebuilding a table that others reference needs foreign keys off, and the pragma is a no-op inside a transaction.
            update("PRAGMA foreign_keys = OFF")
            try {
                tx {
                    for (statement in script.split(";").map { it.trim() }.filter { it.isNotEmpty() }) update(statement)
                    check(read("PRAGMA foreign_key_check") { it.getString(1) }.isEmpty()) { "Migration $name left dangling foreign keys" }
                    update("INSERT INTO SchemaMigrations (Name) VALUES (?)", name)
                }
            } finally {
                update("PRAGMA foreign_keys = ON")
            }
        }
    }

    companion object {
        private val MIGRATIONS = listOf("V1__storefront.sql", "V2__scope_idempotency_by_customer.sql")
    }
}
