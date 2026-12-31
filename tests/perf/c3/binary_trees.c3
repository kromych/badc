module binary_trees;

extern fn void* malloc(usz size);
extern fn void free(void* ptr);
extern fn void abort();

struct Node
{
    Node* left;
    Node* right;
}

fn Node* build(int depth)
{
    Node* node = malloc(Node::size);
    if (node == null) abort();
    node.left = depth > 0 ? build(depth - 1) : null;
    node.right = depth > 0 ? build(depth - 1) : null;
    return node;
}

fn long count_nodes(Node* tree)
{
    if (tree.left == null) return 1;
    return 1 + count_nodes(tree.left) + count_nodes(tree.right);
}

fn void destroy(Node* tree)
{
    if (tree.left != null)
    {
        destroy(tree.left);
        destroy(tree.right);
    }
    free(tree);
}

fn double bench(int depth) @export("bench")
{
    Node* stretch = build(depth + 1);
    long total = count_nodes(stretch);
    destroy(stretch);
    Node* long_lived = build(depth);
    for (int d = 4; d <= depth; d += 2)
    {
        long iterations = 1L << (depth - d + 4);
        for (long i = 0; i < iterations; i++)
        {
            Node* tree = build(d);
            total += count_nodes(tree);
            destroy(tree);
        }
    }
    total += count_nodes(long_lived);
    destroy(long_lived);
    return (double)total;
}
