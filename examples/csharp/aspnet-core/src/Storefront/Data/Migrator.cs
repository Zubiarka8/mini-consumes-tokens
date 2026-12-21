using System.Reflection;
using Microsoft.EntityFrameworkCore;

namespace Storefront.Data;

/// <summary>Applies the embedded Migrations/V*.sql files once each, in name order.</summary>
public static class Migrator
{
    public static void Apply(StoreDb db)
    {
        // WAL lets readers run while the single writer commits.
        db.Database.ExecuteSqlRaw("PRAGMA journal_mode=WAL");
        db.Database.ExecuteSqlRaw("CREATE TABLE IF NOT EXISTS SchemaVersions (Name TEXT PRIMARY KEY)");
        var assembly = Assembly.GetExecutingAssembly();
        foreach (var resource in assembly.GetManifestResourceNames().Where(n => n.EndsWith(".sql")).Order())
        {
            var name = resource.Split('.')[^2];
            var applied = db.Database.SqlQueryRaw<int>("SELECT COUNT(*) AS Value FROM SchemaVersions WHERE Name = {0}", name).AsEnumerable().First();
            if (applied > 0) continue;
            using var reader = new StreamReader(assembly.GetManifestResourceStream(resource)!);
            using var tx = db.Database.BeginTransaction();
            db.Database.ExecuteSqlRaw(reader.ReadToEnd().Replace("{", "{{").Replace("}", "}}"));
            db.Database.ExecuteSqlRaw("INSERT INTO SchemaVersions (Name) VALUES ({0})", name);
            tx.Commit();
        }
    }
}
