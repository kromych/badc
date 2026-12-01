
vla_scope_reclaim_loop.x64:	file format elf64-x86-64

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
               	pushq	%rbp
               	movq	%rsp, %rbp
               	subq	$0x10, %rsp
               	xorl	%esi, %esi
               	movq	%rsi, %rdi
               	movq	%rsp, %r8
               	movl	$0x100, %eax            # imm = 0x100
               	movq	%rax, %r11
               	addq	$0xf, %r11
               	andq	$-0x10, %r11
               	movq	%rsp, %rcx
               	subq	%r11, %rcx
               	shrq	$0xc, %r11
               	testq	%r11, %r11
               	je	<addr>
               	subq	$0x1000, %rsp           # imm = 0x1000
               	movq	$0x0, (%rsp)
               	subq	$0x1, %r11
               	jne	<addr>
               	movq	%rcx, %rsp
               	xorl	%eax, %eax
               	movl	%eax, (%rcx,%rax,4)
               	leaq	0x1(%rax), %rdx
               	movl	%edx, 0x4(%rcx,%rax,4)
               	leaq	0x2(%rax), %rdx
               	movl	%edx, 0x8(%rcx,%rax,4)
               	leaq	0x3(%rax), %rdx
               	movl	%edx, 0xc(%rcx,%rax,4)
               	addq	$0x4, %rax
               	cmpl	$0x40, %eax
               	jl	<addr>
               	movq	%rsi, %rax
               	andq	$0x3f, %rax
               	movslq	(%rcx,%rax,4), %rax
               	addq	%rax, %rdi
               	movq	%r8, %rsp
               	incq	%rsi
               	cmpl	$0x186a0, %esi          # imm = 0x186A0
               	jl	<addr>
               	xorl	%eax, %eax
               	movq	%rax, %rcx
               	movq	%rax, %rdx
               	andq	$0x3f, %rdx
               	addq	%rcx, %rdx
               	leaq	0x1(%rax), %rcx
               	andq	$0x3f, %rcx
               	addq	%rcx, %rdx
               	leaq	0x2(%rax), %rcx
               	andq	$0x3f, %rcx
               	addq	%rcx, %rdx
               	leaq	0x3(%rax), %rcx
               	andq	$0x3f, %rcx
               	addq	%rdx, %rcx
               	addq	$0x4, %rax
               	cmpl	$0x186a0, %eax          # imm = 0x186A0
               	jl	<addr>
               	xorl	%eax, %eax
               	movl	$0x1, %edx
               	cmpq	%rcx, %rdi
               	cmovneq	%rdx, %rax
               	leave
               	retq
