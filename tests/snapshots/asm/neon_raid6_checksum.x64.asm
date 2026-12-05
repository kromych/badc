
neon_raid6_checksum.x64:	file format elf64-x86-64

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

<main>:
               	subq	$0x48, %rsp
               	xorl	%r8d, %r8d
               	leaq	<rip>, %r9 # <addr>
               	xorl	%eax, %eax
               	movq	%r8, %rcx
               	shlq	$0x9, %rcx
               	addq	%r9, %rcx
               	imulq	$0x43, %r8, %rdx
               	imulq	$0xd, %rax, %rsi
               	addq	%rdx, %rsi
               	movq	%rax, %rdi
               	sarq	$0x3, %rdi
               	imulq	$0x7, %rdi, %rdi
               	addq	%rdi, %rsi
               	incq	%rsi
               	andq	$0xff, %rsi
               	movb	%sil, (%rcx,%rax)
               	leaq	0x1(%rax), %rsi
               	imulq	$0xd, %rsi, %rdi
               	addq	%rdx, %rdi
               	sarq	$0x3, %rsi
               	imulq	$0x7, %rsi, %rsi
               	addq	%rdi, %rsi
               	incq	%rsi
               	andq	$0xff, %rsi
               	movb	%sil, 0x1(%rcx,%rax)
               	leaq	0x2(%rax), %rsi
               	imulq	$0xd, %rsi, %rdi
               	addq	%rdx, %rdi
               	sarq	$0x3, %rsi
               	imulq	$0x7, %rsi, %rsi
               	addq	%rdi, %rsi
               	incq	%rsi
               	andq	$0xff, %rsi
               	movb	%sil, 0x2(%rcx,%rax)
               	leaq	0x3(%rax), %rsi
               	imulq	$0xd, %rsi, %rdi
               	addq	%rdx, %rdi
               	sarq	$0x3, %rsi
               	imulq	$0x7, %rsi, %rsi
               	addq	%rdi, %rsi
               	incq	%rsi
               	andq	$0xff, %rsi
               	movb	%sil, 0x3(%rcx,%rax)
               	addq	$0x4, %rax
               	cmpl	$0x200, %eax            # imm = 0x200
               	jl	<addr>
               	movq	%r8, %rcx
               	shlq	$0x9, %rcx
               	addq	%r9, %rcx
               	movq	%rcx, 0x8(%rsp,%r8,8)
               	incq	%r8
               	cmpl	$0x7, %r8d
               	jl	<addr>
               	xorl	%edi, %edi
               	movq	%rdi, %rax
               	leaq	<rip>, %r8 # <addr>
               	leaq	0x800(%r8), %rcx
               	movzbq	(%rcx,%rax), %rcx
               	movq	%rcx, %rdx
               	shlq	%rdx
               	movl	$0x1d, %esi
               	testb	$-0x80, %cl
               	cmoveq	%rdi, %rsi
               	xorq	%rsi, %rdx
               	andq	$0xff, %rdx
               	leaq	0x600(%r8), %rsi
               	movzbq	(%rsi,%rax), %rsi
               	xorq	%rsi, %rdx
               	xorq	%rsi, %rcx
               	movq	%rdx, %rsi
               	shlq	%rsi
               	movl	$0x1d, %r9d
               	testb	$-0x80, %dl
               	cmoveq	%rdi, %r9
               	xorq	%r9, %rsi
               	andq	$0xff, %rsi
               	leaq	0x400(%r8), %rdx
               	movzbq	(%rdx,%rax), %rdx
               	xorq	%rdx, %rsi
               	xorq	%rdx, %rcx
               	movq	%rsi, %rdx
               	shlq	%rdx
               	movl	$0x1d, %r8d
               	testb	$-0x80, %sil
               	cmoveq	%rdi, %r8
               	xorq	%r8, %rdx
               	andq	$0xff, %rdx
               	leaq	<rip>, %r8 # <addr>
               	leaq	0x200(%r8), %rsi
               	movzbq	(%rsi,%rax), %rsi
               	xorq	%rsi, %rdx
               	xorq	%rsi, %rcx
               	movq	%rdx, %rsi
               	shlq	%rsi
               	movl	$0x1d, %r9d
               	xorl	%r10d, %r10d
               	testb	$-0x80, %dl
               	cmoveq	%r10, %r9
               	xorq	%r9, %rsi
               	andq	$0xff, %rsi
               	movzbq	(%r8,%rax), %rdx
               	xorq	%rdx, %rsi
               	xorq	%rdx, %rcx
               	leaq	<rip>, %rdx # <addr>
               	movb	%cl, (%rdx,%rax)
               	leaq	<rip>, %rcx # <addr>
               	movb	%sil, (%rcx,%rax)
               	incq	%rax
               	cmpl	$0x200, %eax            # imm = 0x200
               	jl	<addr>
               	leaq	<rip>, %rdi # <addr>
               	leaq	<rip>, %rsi # <addr>
               	movabsq	$-0x340d631b7bdddcdb, %rdx # imm = 0xCBF29CE484222325
               	movabsq	$0x100000001b3, %r8     # imm = 0x100000001B3
               	xorl	%eax, %eax
               	movzbq	(%rsi,%rax), %rcx
               	xorq	%rdx, %rcx
               	imulq	%r8, %rcx
               	movzbq	0x1(%rsi,%rax), %rdx
               	xorq	%rdx, %rcx
               	imulq	%r8, %rcx
               	movzbq	0x2(%rsi,%rax), %rdx
               	xorq	%rdx, %rcx
               	imulq	%r8, %rcx
               	movzbq	0x3(%rsi,%rax), %rdx
               	xorq	%rdx, %rcx
               	movq	%rcx, %rdx
               	imulq	%r8, %rdx
               	addq	$0x4, %rax
               	cmpl	$0x200, %eax            # imm = 0x200
               	jl	<addr>
               	movabsq	$0x100000001b3, %rsi    # imm = 0x100000001B3
               	xorl	%eax, %eax
               	movzbq	(%rdi,%rax), %rcx
               	xorq	%rdx, %rcx
               	imulq	%rsi, %rcx
               	movzbq	0x1(%rdi,%rax), %rdx
               	xorq	%rdx, %rcx
               	imulq	%rsi, %rcx
               	movzbq	0x2(%rdi,%rax), %rdx
               	xorq	%rdx, %rcx
               	imulq	%rsi, %rcx
               	movzbq	0x3(%rdi,%rax), %rdx
               	xorq	%rdx, %rcx
               	movq	%rcx, %rdx
               	imulq	%rsi, %rdx
               	addq	$0x4, %rax
               	nopl	(%rax,%rax)
               	cmpl	$0x200, %eax            # imm = 0x200
               	jl	<addr>
               	movl	$0x7, %eax
               	xorl	%ecx, %ecx
               	testq	%rdx, %rdx
               	cmovneq	%rcx, %rax
               	addq	$0x48, %rsp
               	retq
