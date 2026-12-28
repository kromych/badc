
remainders_past_the_registers.x64:	file format elf64-x86-64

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

<f>:
               	subq	$0x28, %rsp
               	pushq	%r15
               	pushq	%r14
               	pushq	%r13
               	pushq	%r12
               	pushq	%rbp
               	pushq	%rbx
               	xorl	%esi, %esi
               	movl	$0x5, %ecx
               	movl	$0x4, %r8d
               	movabsq	$-0x3333333333333333, %r15 # imm = 0xCCCCCCCCCCCCCCCD
               	movq	%rdi, %r12
               	andq	$0x7, %r12
               	movq	%rdi, %r9
               	shrq	%r9
               	movabsq	$0x5555555555555556, %r10 # imm = 0x5555555555555556
               	movq	%r9, %rax
               	mulq	%r10
               	imull	$0x6, %edx, %r10d
               	movq	%r10, 0x40(%rsp)
               	movabsq	$0x5555555555555556, %r10 # imm = 0x5555555555555556
               	movq	%r9, %rax
               	mulq	%r10
               	imull	$0x6, %edx, %r10d
               	movq	%r10, 0x38(%rsp)
               	jmp	<addr>
               	movq	%r8, %rcx
               	movq	%r13, %r8
               	cmpq	%rdi, %r8
               	jae	<addr>
               	leaq	0x1(%r8), %r13
               	movl	$0x1, %edx
               	xorl	%eax, %eax
               	cmpq	%rdi, %rax
               	jae	<addr>
               	movl	$0x1, %ecx
               	testq	%r8, %r8
               	cmovneq	%rcx, %rsi
               	incq	%rax
               	cmpq	%rdi, %rax
               	jb	<addr>
               	addq	%r12, %rsi
               	cmpq	%rdi, %rdx
               	jae	<addr>
               	leaq	0x1(%rdx), %rax
               	movq	%rdx, <rip> # <addr>
               	movq	%rax, %rdx
               	jmp	<addr>
               	movl	$0x1, %r14d
               	movl	%edi, %r10d
               	subl	0x40(%rsp), %r10d
               	movq	%r10, 0x48(%rsp)
               	movslq	%r13d, %r11
               	cmpl	0x48(%rsp), %r14d
               	jae	<addr>
               	leaq	0x1(%r14), %rcx
               	movq	%r14, <rip> # <addr>
               	movl	$0x1, %eax
               	movq	%rcx, %r14
               	testq	%rax, %rax
               	je	<addr>
               	movq	%rsi, %rax
               	mulq	%r15
               	shrq	$0x2, %rdx
               	leal	(%rdx,%rdx,4), %eax
               	movl	%esi, %r9d
               	subl	%eax, %r9d
               	leaq	0x1(%rsi), %rbx
               	movq	%rbx, %rax
               	mulq	%r15
               	movq	%rdx, %rbp
               	shrq	$0x2, %rbp
               	movq	%r11, %rcx
               	testq	%rcx, %rcx
               	je	<addr>
               	nopw	(%rax,%rax)
               	cmpl	$0x1, %r9d
               	jne	<addr>
               	leaq	(%rbp,%rbp,4), %rax
               	movq	%rbx, %rdx
               	subq	%rax, %rdx
               	testq	%rdx, %rdx
               	je	<addr>
               	xorl	%ecx, %ecx
               	jmp	<addr>
               	xorl	%eax, %eax
               	xorl	%ecx, %ecx
               	movl	%edi, %r9d
               	subl	0x38(%rsp), %r9d
               	movq	%rcx, %rax
               	cmpl	%r9d, %eax
               	jae	<addr>
               	leaq	0x1(%rax), %r10
               	movq	%rax, <rip> # <addr>
               	movl	$0x1, %edx
               	movq	%r10, %rax
               	testq	%rdx, %rdx
               	je	<addr>
               	cmpq	$0x1, %r13
               	je	<addr>
               	imulq	$0x1f, %rsi, %rsi
               	nopl	(%rax,%rax)
               	cmpl	%r9d, %eax
               	jb	<addr>
               	movq	%rcx, %rdx
               	jmp	<addr>
               	leaq	(%rsi,%rcx), %rax
               	popq	%rbx
               	popq	%rbp
               	popq	%r12
               	popq	%r13
               	popq	%r14
               	popq	%r15
               	addq	$0x28, %rsp
               	retq

<main>:
               	subq	$0x18, %rsp
               	movl	$0x7, %edi
               	callq	<addr>
               	movq	%rax, %rcx
               	cmpq	$0xfe, %rcx
               	je	<addr>
               	movq	%rcx, 0x8(%rsp)
               	movq	%rcx, %rsi
               	leaq	<rip>, %rdi
               	movb	$0x0, %al
               	callq	<addr>
               	movq	0x8(%rsp), %rcx
               	cmpq	$0xfe, %rcx
               	setne	%al
               	movzbq	%al, %rax
               	addq	$0x18, %rsp
               	retq
