using Microsoft.EntityFrameworkCore;
using Storefront.Data;

namespace Storefront.Services;

/// <summary>
/// Serializes every multi-row write in this process and wraps it in one transaction. SQLite has no row locks,
/// so the single gate stands in for "lock stock rows in a fixed order": no two writers interleave, and callers
/// reload what they need by id inside the gate instead of trusting a stale entity.
/// shortcut: one process only; a server database would use SELECT ... FOR UPDATE ordered by id.
/// </summary>
public class WriteGate
{
    private readonly object _gate = new();

    public T Run<T>(StoreDb db, Func<T> work)
    {
        lock (_gate)
        {
            db.ChangeTracker.Clear();
            using var tx = db.Database.BeginTransaction();
            try
            {
                var result = work();
                db.SaveChanges();
                tx.Commit();
                return result;
            }
            catch
            {
                tx.Rollback();
                db.ChangeTracker.Clear();
                throw;
            }
        }
    }

    public void Run(StoreDb db, Action work) => Run<object?>(db, () => { work(); return null; });
}
