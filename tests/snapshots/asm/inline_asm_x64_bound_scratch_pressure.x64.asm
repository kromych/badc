
inline_asm_x64_bound_scratch_pressure.x64:	file format elf64-x86-64

Disassembly of section .text:

<_start>:
               	xorl	%ebp, %ebp
               	movq	%rsp, %rdi
               	movl	$<entry_off>, %esi
               	callq	<addr>
               	ud2
               	int3
               	int3
               	int3
               	int3
               	int3
               	int3
               	int3
               	int3
               	int3
               	int3
               	int3
               	int3
               	int3
               	int3
               	int3

<store_constants>:
               	pushq	%rbx
               	movq	%r9, %rax
               	movq	%rdi, %rbx
               	xorq	%rax, %rbx
               	movl	$0x5, %r10d
               	leaq	<rip>, %r11 # <addr>
               	movl	$0x1, %r9d
               	movq	%r10, (%r11,%r9,8)
               	movq	<rip>, %r9 # <addr>
               	shlq	%rdi
               	addq	%r9, %rdi
               	leaq	(%rsi,%rsi,2), %rsi
               	addq	%rdi, %rsi
               	leaq	(%rdx,%rdx,4), %rdx
               	addq	%rsi, %rdx
               	imulq	$0x7, %rcx, %rcx
               	addq	%rdx, %rcx
               	imulq	$0xb, %r8, %rdx
               	addq	%rdx, %rcx
               	imulq	$0xd, %rax, %rax
               	addq	%rcx, %rax
               	addq	%rbx, %rax
               	popq	%rbx
               	retq

<add_constants>:
               	pushq	%r12
               	pushq	%rbx
               	movq	%r8, %rax
               	movq	%r9, %rbx
               	movl	$0x64, %r12d
               	movl	$0x1, %r10d
               	movl	$0x2, %r11d
               	movl	$0x3, %r9d
               	addq	%r10, %r12
               	addq	%r11, %r12
               	addq	%r9, %r12
               	shlq	%rdi
               	addq	%r12, %rdi
               	leaq	(%rsi,%rsi,2), %rsi
               	addq	%rdi, %rsi
               	leaq	(%rdx,%rdx,4), %rdx
               	addq	%rsi, %rdx
               	imulq	$0x7, %rcx, %rcx
               	addq	%rdx, %rcx
               	imulq	$0xb, %rax, %rax
               	addq	%rcx, %rax
               	imulq	$0xd, %rbx, %rcx
               	addq	%rcx, %rax
               	popq	%rbx
               	popq	%r12
               	retq

<add_spilled>:
               	pushq	%r14
               	pushq	%r13
               	pushq	%r12
               	pushq	%rbx
               	movq	0x78(%rdi), %rax
               	movq	0x80(%rdi), %rcx
               	movq	0x88(%rdi), %rdx
               	xorl	%r8d, %r8d
               	movq	%r8, %rbx
               	addq	%rax, %rbx
               	addq	%rcx, %rbx
               	addq	%rdx, %rbx
               	movq	(%rdi), %rcx
               	imulq	%rsi, %rcx
               	movq	0x8(%rdi), %rax
               	imulq	%rsi, %rax
               	leaq	(%rcx,%rax), %r9
               	movq	0x10(%rdi), %rcx
               	imulq	%rsi, %rcx
               	leaq	(%rax,%rcx), %rdx
               	addq	%r9, %rcx
               	movl	$0x1, %eax
               	movq	%rcx, %r8
               	xorq	%rax, %r8
               	addq	%rdx, %r8
               	xorq	%rax, %rdx
               	addq	%r9, %rdx
               	movq	%rdx, %r9
               	xorq	%rax, %r9
               	addq	%rcx, %r9
               	movl	$0x2, %ecx
               	movq	%r9, %r10
               	xorq	%rcx, %r10
               	addq	%r8, %r10
               	xorq	%rcx, %r8
               	addq	%r8, %rdx
               	leaq	(%rbx,%rdx), %r8
               	leaq	(%r10,%r10,2), %r10
               	addq	%r10, %r8
               	xorq	%rcx, %rdx
               	addq	%r9, %rdx
               	leaq	(%rdx,%rdx,4), %rdx
               	leaq	(%r8,%rdx), %r13
               	movq	0x18(%rdi), %r8
               	imulq	%rsi, %r8
               	movq	0x20(%rdi), %rdx
               	imulq	%rsi, %rdx
               	leaq	(%r8,%rdx), %r11
               	movq	0x28(%rdi), %r8
               	imulq	%rsi, %r8
               	leaq	(%rdx,%r8), %r9
               	movq	0x30(%rdi), %rdx
               	imulq	%rsi, %rdx
               	leaq	(%r8,%rdx), %rbx
               	movq	%rbx, %r8
               	xorq	%rax, %r8
               	leaq	(%r9,%r8), %r12
               	xorq	%rax, %r9
               	addq	%r11, %r9
               	movq	%r12, %r8
               	xorq	%rcx, %r8
               	leaq	(%r9,%r8), %r10
               	imulq	$0x7, %r10, %r8
               	leaq	(%r13,%r8), %r14
               	movq	0x38(%rdi), %r8
               	imulq	%rsi, %r8
               	leaq	(%rdx,%r8), %r13
               	movq	%r13, %rdx
               	xorq	%rax, %rdx
               	addq	%rdx, %rbx
               	movq	%rbx, %rdx
               	xorq	%rcx, %rdx
               	addq	%r12, %rdx
               	imulq	$0xb, %rdx, %rdx
               	addq	%rdx, %r14
               	movq	0x40(%rdi), %rdx
               	imulq	%rsi, %rdx
               	leaq	(%r8,%rdx), %r12
               	movq	%r12, %r8
               	xorq	%rax, %r8
               	addq	%r8, %r13
               	movq	%r13, %r8
               	xorq	%rcx, %r8
               	addq	%rbx, %r8
               	imulq	$0xd, %r8, %r8
               	addq	%r8, %r14
               	movq	0x48(%rdi), %r8
               	imulq	%rsi, %r8
               	leaq	(%rdx,%r8), %rbx
               	movq	%rbx, %rdx
               	xorq	%rax, %rdx
               	addq	%rdx, %r12
               	movq	%r12, %rdx
               	xorq	%rcx, %rdx
               	addq	%r13, %rdx
               	imulq	$0x11, %rdx, %rdx
               	addq	%rdx, %r14
               	movq	0x50(%rdi), %rdx
               	imulq	%rsi, %rdx
               	leaq	(%r8,%rdx), %r13
               	movq	%r13, %r8
               	xorq	%rax, %r8
               	addq	%r8, %rbx
               	movq	%rbx, %r8
               	xorq	%rcx, %r8
               	addq	%r12, %r8
               	imulq	$0x13, %r8, %r8
               	addq	%r8, %r14
               	movq	0x58(%rdi), %r8
               	imulq	%rsi, %r8
               	leaq	(%rdx,%r8), %r12
               	movq	%r12, %rdx
               	xorq	%rax, %rdx
               	addq	%rdx, %r13
               	movq	%r13, %rdx
               	xorq	%rcx, %rdx
               	addq	%rbx, %rdx
               	imulq	$0x17, %rdx, %rdx
               	addq	%rdx, %r14
               	movq	0x60(%rdi), %rdx
               	imulq	%rsi, %rdx
               	leaq	(%r8,%rdx), %rbx
               	movq	%rbx, %r8
               	xorq	%rax, %r8
               	addq	%r8, %r12
               	movq	%r12, %r8
               	xorq	%rcx, %r8
               	addq	%r13, %r8
               	imulq	$0x1d, %r8, %r8
               	addq	%r8, %r14
               	movq	0x68(%rdi), %r8
               	imulq	%rsi, %r8
               	leaq	(%rdx,%r8), %r13
               	movq	%r13, %rdx
               	xorq	%rax, %rdx
               	addq	%rdx, %rbx
               	movq	%rbx, %rdx
               	xorq	%rcx, %rdx
               	addq	%r12, %rdx
               	imulq	$0x1f, %rdx, %rdx
               	leaq	(%r14,%rdx), %r12
               	movq	0x70(%rdi), %rdx
               	imulq	%rsi, %rdx
               	leaq	(%r8,%rdx), %rsi
               	movq	%rsi, %rdi
               	xorq	%rax, %rdi
               	addq	%r13, %rdi
               	movq	%rdi, %r8
               	xorq	%rcx, %r8
               	addq	%rbx, %r8
               	imulq	$0x25, %r8, %r8
               	addq	%r12, %r8
               	addq	%r11, %rdx
               	movq	%rdx, %r11
               	xorq	%rax, %r11
               	addq	%r11, %rsi
               	movq	%rsi, %r11
               	xorq	%rcx, %r11
               	addq	%r11, %rdi
               	imulq	$0x29, %rdi, %rdi
               	addq	%r8, %rdi
               	xorq	%rax, %r9
               	leaq	(%rdx,%r9), %rax
               	movq	%rax, %rdx
               	xorq	%rcx, %rdx
               	addq	%rsi, %rdx
               	imulq	$0x2b, %rdx, %rdx
               	addq	%rdi, %rdx
               	xorq	%rcx, %r10
               	addq	%r10, %rax
               	imulq	$0x2f, %rax, %rax
               	addq	%rdx, %rax
               	popq	%rbx
               	popq	%r12
               	popq	%r13
               	popq	%r14
               	retq

<main>:
               	subq	$0x98, %rsp
               	xorl	%eax, %eax
               	leaq	(%rax,%rax,2), %rdx
               	incq	%rdx
               	movq	%rdx, (%rsp,%rax,8)
               	incq	%rax
               	nopw	(%rax,%rax)
               	cmpl	$0x12, %eax
               	jl	<addr>
               	movq	<rip>, %rdi # <addr>
               	movq	<rip>, %rsi # <addr>
               	movq	<rip>, %rdx # <addr>
               	movq	<rip>, %rcx # <addr>
               	movq	<rip>, %r8 # <addr>
               	movq	<rip>, %r9 # <addr>
               	callq	<addr>
               	cmpq	$0xc4, %rax
               	jne	<addr>
               	movq	<rip>, %rax # <addr>
               	cmpq	$0x5, %rax
               	je	<addr>
               	movl	$0x1, %eax
               	addq	$0x98, %rsp
               	retq
               	movq	<rip>, %rdi # <addr>
               	movq	<rip>, %rsi # <addr>
               	movq	<rip>, %rdx # <addr>
               	movq	<rip>, %rcx # <addr>
               	movq	<rip>, %r8 # <addr>
               	movq	<rip>, %r9 # <addr>
               	callq	<addr>
               	cmpq	$0x122, %rax            # imm = 0x122
               	je	<addr>
               	movl	$0x2, %eax
               	addq	$0x98, %rsp
               	retq
               	movq	<rip>, %rsi # <addr>
               	leaq	(%rsp), %rdi
               	callq	<addr>
               	cmpq	$0x3ad34, %rax          # imm = 0x3AD34
               	je	<addr>
               	movl	$0x3, %eax
               	addq	$0x98, %rsp
               	retq
               	movl	$0x2a, %eax
               	addq	$0x98, %rsp
               	retq
