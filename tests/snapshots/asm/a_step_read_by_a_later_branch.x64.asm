
a_step_read_by_a_later_branch.x64:	file format elf64-x86-64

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

<separators>:
               	leaq	0x2(%rdi), %rcx
               	movabsq	$-0x5555555555555555, %rsi # imm = 0xAAAAAAAAAAAAAAAB
               	movq	%rcx, %rax
               	mulq	%rsi
               	shrq	%rdx
               	leaq	(%rdx,%rdx,2), %rax
               	subq	%rax, %rcx
               	xorl	%eax, %eax
               	subq	$0x1, %rdi
               	jb	<addr>
               	leaq	-0x1(%rcx), %rdx
               	testq	%rcx, %rcx
               	jne	<addr>
               	testq	%rdi, %rdi
               	je	<addr>
               	incl	%eax
               	movl	$0x2, %ecx
               	subq	$0x1, %rdi
               	nop
               	jae	<addr>
               	jmp	<addr>
               	movq	%rdx, %rcx
               	subq	$0x1, %rdi
               	jae	<addr>
               	jmp	<addr>
               	movq	%rdx, %rcx
               	subq	$0x1, %rdi
               	jae	<addr>
               	retq

<group>:
               	xorl	%ecx, %ecx
               	movsbq	(%rdi,%rcx), %rax
               	cmpl	$0x30, %eax
               	jl	<addr>
               	cmpl	$0x39, %eax
               	jg	<addr>
               	incq	%rcx
               	movsbq	(%rdi,%rcx), %rax
               	nopl	(%rax)
               	cmpl	$0x30, %eax
               	jge	<addr>
               	leaq	0x2(%rcx), %r8
               	movabsq	$-0x5555555555555555, %r9 # imm = 0xAAAAAAAAAAAAAAAB
               	movq	%r8, %rax
               	mulq	%r9
               	shrq	%rdx
               	leaq	(%rdx,%rdx,2), %rax
               	subq	%rax, %r8
               	subq	$0x1, %rcx
               	jb	<addr>
               	incq	%rsi
               	incq	%rdi
               	movsbq	-0x1(%rdi), %rax
               	movb	%al, -0x1(%rsi)
               	leaq	-0x1(%r8), %rax
               	nopl	(%rax,%rax)
               	testq	%r8, %r8
               	jne	<addr>
               	testq	%rcx, %rcx
               	je	<addr>
               	incq	%rsi
               	movb	$0x2c, -0x1(%rsi)
               	movl	$0x2, %r8d
               	subq	$0x1, %rcx
               	nopl	(%rax,%rax)
               	jae	<addr>
               	jmp	<addr>
               	movq	%rax, %r8
               	subq	$0x1, %rcx
               	jae	<addr>
               	jmp	<addr>
               	movq	%rax, %r8
               	subq	$0x1, %rcx
               	jae	<addr>
               	incq	%rsi
               	incq	%rdi
               	movsbq	-0x1(%rdi), %rax
               	movb	%al, -0x1(%rsi)
               	testq	%rax, %rax
               	jne	<addr>
               	retq

<main>:
               	subq	$0x28, %rsp
               	leaq	<rip>, %rdi
               	leaq	(%rsp), %rsi
               	callq	<addr>
               	leaq	(%rsp), %rax
               	leaq	<rip>, %rcx
               	movsbq	(%rax), %rdx
               	testq	%rdx, %rdx
               	je	<addr>
               	movsbq	(%rcx), %rsi
               	cmpl	%esi, %edx
               	jne	<addr>
               	incq	%rax
               	incq	%rcx
               	movsbq	(%rax), %rdx
               	nopw	(%rax,%rax)
               	testq	%rdx, %rdx
               	jne	<addr>
               	movsbq	(%rax), %rax
               	movsbq	(%rcx), %rcx
               	cmpl	%ecx, %eax
               	je	<addr>
               	movl	$0x14, %eax
               	addq	$0x28, %rsp
               	retq
               	leaq	<rip>, %rdi
               	leaq	(%rsp), %rsi
               	callq	<addr>
               	leaq	(%rsp), %rax
               	leaq	<rip>, %rcx
               	movsbq	(%rax), %rdx
               	testq	%rdx, %rdx
               	je	<addr>
               	movsbq	(%rcx), %rsi
               	cmpl	%esi, %edx
               	jne	<addr>
               	incq	%rax
               	incq	%rcx
               	movsbq	(%rax), %rdx
               	testq	%rdx, %rdx
               	jne	<addr>
               	movsbq	(%rax), %rax
               	movsbq	(%rcx), %rcx
               	cmpl	%ecx, %eax
               	je	<addr>
               	movl	$0x15, %eax
               	addq	$0x28, %rsp
               	retq
               	leaq	<rip>, %rdi
               	leaq	(%rsp), %rsi
               	callq	<addr>
               	leaq	(%rsp), %rax
               	leaq	<rip>, %rcx
               	movsbq	(%rax), %rdx
               	testq	%rdx, %rdx
               	je	<addr>
               	movsbq	(%rcx), %rsi
               	cmpl	%esi, %edx
               	jne	<addr>
               	incq	%rax
               	incq	%rcx
               	movsbq	(%rax), %rdx
               	testq	%rdx, %rdx
               	jne	<addr>
               	movsbq	(%rax), %rax
               	movsbq	(%rcx), %rcx
               	cmpl	%ecx, %eax
               	je	<addr>
               	movl	$0x16, %eax
               	addq	$0x28, %rsp
               	retq
               	xorl	%eax, %eax
               	addq	$0x28, %rsp
               	retq
