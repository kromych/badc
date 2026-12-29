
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
               	movl	$0x5, %r13d
               	movabsq	$0x101010101010101, %rax # imm = 0x101010101010101
               	movq	%rax, 0x40(%rbx)
               	movq	%rax, 0x48(%rbx)
               	movq	%rax, 0x50(%rbx)
               	movq	%rax, 0x58(%rbx)
               	movq	%rax, 0x60(%rbx)
               	movq	%rax, 0x68(%rbx)
               	movq	%rax, 0x70(%rbx)
               	movq	%rax, 0x78(%rbx)
               	movq	%r13, (%rbx)
               	movq	$0x6, 0x8(%rbx)
               	movq	$0x7, 0x10(%rbx)
               	movq	$0x8, 0x18(%rbx)
               	xorl	%r15d, %r15d
               	movl	$0x1, %r14d
               	jmp	<addr>
               	movl	%ecx, %r15d
               	orl	%eax, %r15d
               	incq	%r14
               	cmpl	$0x3, %r14d
               	jg	<addr>
               	movq	%r13, %rax
               	imulq	%r14, %rax
               	movq	%rax, %r11
               	addq	$0xf, %r11
               	andq	$-0x10, %r11
               	movq	%rsp, %r12
               	subq	%r11, %r12
               	shrq	$0xc, %r11
               	testq	%r11, %r11
               	je	<addr>
               	subq	$0x1000, %rsp           # imm = 0x1000
               	movq	$0x0, (%rsp)
               	subq	$0x1, %r11
               	jne	<addr>
               	movq	%r12, %rsp
               	movq	%r13, %rdx
               	imulq	%r14, %rdx
               	movq	%r12, %rdi
               	movq	%r14, %rsi
               	callq	<addr>
               	movq	%r12, %rdi
               	movq	%r14, %rsi
               	callq	<addr>
               	leaq	0x40(%rbx), %rcx
               	testb	$0x3f, %cl
               	movl	$0x1, %eax
               	jne	<addr>
               	movq	%rbx, %rcx
               	andl	$0xff, %ecx
               	testl	%ecx, %ecx
               	setne	%cl
               	movzbq	%cl, %rcx
               	orl	%r15d, %ecx
               	cmpb	$0x1, 0x51(%rbx)
               	jne	<addr>
               	cmpq	$0x8, %cs:0x18(%rbx)
               	setne	%dl
               	movzbq	%dl, %rdx
               	testq	%rdx, %rdx
               	jne	<addr>
               	movq	%r13, %rax
               	imulq	%r14, %rax
               	movsbq	-0x1(%r12,%rax), %rax
               	cmpl	%r14d, %eax
               	setne	%al
               	movzbq	%al, %rax
               	jmp	<addr>
               	movq	%rax, %rdx
               	jmp	<addr>
               	movq	%rax, %rcx
               	jmp	<addr>
               	movq	%r15, %rax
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
               	movl	$0x7, %r10d
               	movq	%r10, -0x18(%rbp)
               	xorl	%r13d, %r13d
               	movabsq	$0x700000000, %rax      # imm = 0x700000000
               	movq	%rax, (%rbx)
               	movabsq	$0x150000000e, %rax     # imm = 0x150000000E
               	movq	%rax, 0x8(%rbx)
               	movabsq	$0x230000001c, %rax     # imm = 0x230000001C
               	movq	%rax, 0x10(%rbx)
               	movabsq	$0x310000002a, %rax     # imm = 0x310000002A
               	movq	%rax, 0x18(%rbx)
               	movl	$0x1, %r14d
               	jmp	<addr>
               	orl	%ecx, %r13d
               	movq	%r12, %rsp
               	incq	%r14
               	cmpl	$0x3, %r14d
               	jg	<addr>
               	movq	%rsp, %r12
               	movq	-0x18(%rbp), %rax
               	imulq	%r14, %rax
               	leaq	0x1(%rax), %rdx
               	movq	%rdx, %r11
               	addq	$0xf, %r11
               	andq	$-0x10, %r11
               	movq	%rsp, %r15
               	subq	%r11, %r15
               	shrq	$0xc, %r11
               	testq	%r11, %r11
               	je	<addr>
               	subq	$0x1000, %rsp           # imm = 0x1000
               	movq	$0x0, %cs:(%rsp)
               	subq	$0x1, %r11
               	jne	<addr>
               	movq	%r15, %rsp
               	movq	%r15, %rdi
               	movq	%r14, %rsi
               	callq	<addr>
               	movq	%r15, %rdi
               	movq	%r14, %rsi
               	callq	<addr>
               	movq	%rbx, %rax
               	testb	$0x7f, %al
               	movl	$0x1, %ecx
               	jne	<addr>
               	cmpl	$0x31, %cs:0x1c(%rbx)
               	setne	%al
               	movzbq	%al, %rax
               	testq	%rax, %rax
               	jne	<addr>
               	movq	-0x18(%rbp), %rax
               	imulq	%r14, %rax
               	movsbq	(%r15,%rax), %rax
               	cmpl	%r14d, %eax
               	setne	%cl
               	movzbq	%cl, %rcx
               	jmp	<addr>
               	movq	%rcx, %rax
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
