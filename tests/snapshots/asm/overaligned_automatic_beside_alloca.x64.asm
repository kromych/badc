
overaligned_automatic_beside_alloca.x64:	file format elf64-x86-64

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

<touch>:
               	movsbq	%sil, %rax
               	movb	%sil, (%rdi)
               	movl	<rip>, %ecx # <addr>
               	addl	%ecx, %eax
               	movl	%eax, <rip> # <addr>
               	retq

<with_alloca>:
               	pushq	%rbp
               	movq	%rsp, %rbp
               	subq	$0x18, %rsp
               	pushq	%rbx
               	pushq	%r15
               	pushq	%r14
               	pushq	%r13
               	pushq	%r12
               	subq	$0x100, %rsp            # imm = 0x100
               	andq	$-0x100, %rsp
               	movq	%rsp, %rbx
               	movl	$0x5, %r14d
               	leaq	0x40(%rbx), %rdi
               	movl	$0x1, %esi
               	movl	$0x40, %edx
               	callq	<addr>
               	movq	$0x5, (%rbx)
               	movq	$0x6, 0x8(%rbx)
               	movq	$0x7, 0x10(%rbx)
               	movq	$0x8, 0x18(%rbx)
               	xorl	%r13d, %r13d
               	movl	$0x1, %r12d
               	jmp	<addr>
               	movl	%ecx, %r13d
               	orl	%eax, %r13d
               	incq	%r12
               	cmpl	$0x3, %r12d
               	jg	<addr>
               	movq	%r14, %rax
               	imulq	%r12, %rax
               	movq	%rax, %r11
               	addq	$0xf, %r11
               	andq	$-0x10, %r11
               	movq	%rsp, %r15
               	subq	%r11, %r15
               	shrq	$0xc, %r11
               	testq	%r11, %r11
               	je	<addr>
               	subq	$0x1000, %rsp           # imm = 0x1000
               	movq	$0x0, (%rsp)
               	subq	$0x1, %r11
               	jne	<addr>
               	movq	%r15, %rsp
               	movq	%r14, %rdx
               	imulq	%r12, %rdx
               	movq	%r15, %rdi
               	movq	%r12, %rsi
               	callq	<addr>
               	movq	%r15, %rdi
               	movq	%r12, %rsi
               	callq	<addr>
               	leaq	0x40(%rbx), %rcx
               	nopw	(%rax,%rax)
               	testb	$0x3f, %cl
               	movl	$0x1, %eax
               	jne	<addr>
               	leaq	(%rbx), %rcx
               	andl	$0xff, %ecx
               	testl	%ecx, %ecx
               	setne	%cl
               	movzbq	%cl, %rcx
               	orl	%r13d, %ecx
               	movsbq	0x51(%rbx), %rdx
               	cmpl	$0x1, %edx
               	jne	<addr>
               	movq	0x18(%rbx), %rdx
               	cmpq	$0x8, %rdx
               	setne	%dl
               	movzbq	%dl, %rdx
               	nopl	(%rax,%rax)
               	testq	%rdx, %rdx
               	jne	<addr>
               	movq	%r14, %rax
               	imulq	%r12, %rax
               	movsbq	-0x1(%r15,%rax), %rax
               	cmpl	%r12d, %eax
               	setne	%al
               	movzbq	%al, %rax
               	jmp	<addr>
               	movq	%rax, %rdx
               	jmp	<addr>
               	movq	%rax, %rcx
               	jmp	<addr>
               	movq	%r13, %rax
               	leaq	-0x40(%rbp), %rsp
               	popq	%r12
               	popq	%r13
               	popq	%r14
               	popq	%r15
               	popq	%rbx
               	leave
               	retq

<with_vla>:
               	pushq	%rbp
               	movq	%rsp, %rbp
               	subq	$0x28, %rsp
               	pushq	%rbx
               	pushq	%r15
               	pushq	%r14
               	pushq	%r13
               	pushq	%r12
               	subq	$0x80, %rsp
               	andq	$-0x80, %rsp
               	movq	%rsp, %rbx
               	movl	$0x7, %r15d
               	movabsq	$0x700000000, %rax      # imm = 0x700000000
               	movq	%rax, (%rbx)
               	movabsq	$0x150000000e, %rax     # imm = 0x150000000E
               	movq	%rax, 0x8(%rbx)
               	movabsq	$0x230000001c, %rax     # imm = 0x230000001C
               	movq	%rax, 0x10(%rbx)
               	movabsq	$0x310000002a, %rax     # imm = 0x310000002A
               	movq	%rax, 0x18(%rbx)
               	xorl	%r13d, %r13d
               	movl	$0x1, %r12d
               	jmp	<addr>
               	orl	%eax, %r13d
               	movq	-0x18(%rbp), %r10
               	movq	%r10, %rsp
               	incq	%r12
               	cmpl	$0x3, %r12d
               	jg	<addr>
               	movq	%rsp, %r10
               	movq	%r10, -0x18(%rbp)
               	movq	%r15, %rax
               	imulq	%r12, %rax
               	leaq	0x1(%rax), %rdx
               	movq	%rdx, %r11
               	addq	$0xf, %r11
               	andq	$-0x10, %r11
               	movq	%rsp, %r14
               	subq	%r11, %r14
               	shrq	$0xc, %r11
               	testq	%r11, %r11
               	je	<addr>
               	subq	$0x1000, %rsp           # imm = 0x1000
               	movq	$0x0, (%rsp)
               	nopl	(%rax)
               	subq	$0x1, %r11
               	jne	<addr>
               	movq	%r14, %rsp
               	movq	%r14, %rdi
               	movq	%r12, %rsi
               	callq	<addr>
               	movq	%r14, %rdi
               	movq	%r12, %rsi
               	nop
               	callq	<addr>
               	leaq	(%rbx), %rcx
               	testb	$0x7f, %cl
               	movl	$0x1, %eax
               	jne	<addr>
               	movl	0x1c(%rbx), %ecx
               	cmpl	$0x31, %ecx
               	setne	%cl
               	movzbq	%cl, %rcx
               	nop
               	testq	%rcx, %rcx
               	jne	<addr>
               	movq	%r15, %rax
               	imulq	%r12, %rax
               	movsbq	(%r14,%rax), %rax
               	cmpl	%r12d, %eax
               	setne	%al
               	movzbq	%al, %rax
               	nop
               	jmp	<addr>
               	movq	%rax, %rcx
               	jmp	<addr>
               	movq	%r13, %rax
               	leaq	-0x50(%rbp), %rsp
               	popq	%r12
               	popq	%r13
               	popq	%r14
               	popq	%r15
               	popq	%rbx
               	leave
               	retq

<main>:
               	pushq	%rax
               	movl	$0x5, %edi
               	callq	<addr>
               	testl	%eax, %eax
               	je	<addr>
               	movl	$0x1, %eax
               	popq	%r11
               	retq
               	movl	$0x7, %edi
               	callq	<addr>
               	testl	%eax, %eax
               	je	<addr>
               	movl	$0x2, %eax
               	popq	%r11
               	retq
               	xorl	%eax, %eax
               	popq	%r11
               	retq
