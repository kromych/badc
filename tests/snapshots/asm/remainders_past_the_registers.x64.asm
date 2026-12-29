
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
               	pushq	%r15
               	pushq	%r14
               	pushq	%r13
               	pushq	%r12
               	pushq	%rbp
               	pushq	%rbx
               	xorl	%esi, %esi
               	movl	$0x5, %ecx
               	movl	$0x4, %r9d
               	movabsq	$0x5555555555555556, %r8 # imm = 0x5555555555555556
               	movq	%rdi, %r13
               	andq	$0x7, %r13
               	movq	%rdi, %rax
               	shrq	%rax
               	mulq	%r8
               	imull	$0x6, %edx, %eax
               	movl	%edi, %r15d
               	subl	%eax, %r15d
               	jmp	<addr>
               	movq	%r9, %rcx
               	movq	%r14, %r9
               	cmpq	%rdi, %r9
               	jae	<addr>
               	leaq	0x1(%r9), %r14
               	movl	$0x1, %edx
               	xorl	%r8d, %r8d
               	movq	%r8, %rax
               	cmpq	%rdi, %rax
               	jae	<addr>
               	movl	$0x1, %ecx
               	testq	%r9, %r9
               	cmovneq	%rcx, %rsi
               	incq	%rax
               	cmpq	%rdi, %rax
               	jb	<addr>
               	addq	%r13, %rsi
               	cmpq	%rdi, %rdx
               	jae	<addr>
               	leaq	0x1(%rdx), %rax
               	movq	%rdx, <rip> # <addr>
               	movq	%rax, %rdx
               	jmp	<addr>
               	movl	$0x1, %ecx
               	movabsq	$-0x3333333333333333, %r10 # imm = 0xCCCCCCCCCCCCCCCD
               	movq	%rsi, %rax
               	mulq	%r10
               	shrq	$0x2, %rdx
               	leal	(%rdx,%rdx,4), %eax
               	movl	%esi, %r11d
               	subl	%eax, %r11d
               	leaq	0x1(%rsi), %rbx
               	movq	%rbx, %rax
               	mulq	%r10
               	movq	%rdx, %rbp
               	shrq	$0x2, %rbp
               	cmpl	%r15d, %ecx
               	jae	<addr>
               	leaq	0x1(%rcx), %r12
               	movq	%rcx, <rip> # <addr>
               	movslq	%r14d, %rcx
               	testq	%rcx, %rcx
               	je	<addr>
               	cmpl	$0x1, %r11d
               	jne	<addr>
               	leaq	(%rbp,%rbp,4), %rax
               	movq	%rbx, %rdx
               	subq	%rax, %rdx
               	testq	%rdx, %rdx
               	je	<addr>
               	movq	%r8, %rcx
               	movq	%r12, %rcx
               	cmpl	%r15d, %ecx
               	jb	<addr>
               	xorl	%ecx, %ecx
               	cmpl	%r15d, %ecx
               	jae	<addr>
               	leaq	0x1(%rcx), %rax
               	movq	%rcx, <rip> # <addr>
               	cmpq	$0x1, %r14
               	je	<addr>
               	imulq	$0x1f, %rsi, %rsi
               	movq	%rax, %rcx
               	cmpl	%r15d, %ecx
               	jb	<addr>
               	jmp	<addr>
               	leaq	(%rsi,%rcx), %rax
               	popq	%rbx
               	popq	%rbp
               	popq	%r12
               	popq	%r13
               	popq	%r14
               	popq	%r15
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
