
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
               	subq	$0x18, %rsp
               	pushq	%r15
               	pushq	%r14
               	pushq	%r13
               	pushq	%r12
               	pushq	%rbp
               	pushq	%rbx
               	xorl	%esi, %esi
               	movl	$0x5, %ecx
               	movl	$0x4, %r8d
               	movabsq	$-0x3333333333333333, %r14 # imm = 0xCCCCCCCCCCCCCCCD
               	movq	%rdi, %r13
               	andq	$0x7, %r13
               	movq	%rdi, %r9
               	shrq	%r9
               	movabsq	$0x5555555555555556, %r10 # imm = 0x5555555555555556
               	movq	%r9, %rax
               	mulq	%r10
               	imull	$0x6, %edx, %eax
               	movl	%edi, %r12d
               	subl	%eax, %r12d
               	movabsq	$0x5555555555555556, %r10 # imm = 0x5555555555555556
               	movq	%r9, %rax
               	mulq	%r10
               	imull	$0x6, %edx, %r10d
               	movq	%r10, 0x38(%rsp)
               	jmp	<addr>
               	movq	%r8, %rcx
               	movq	%r15, %r8
               	cmpq	%rdi, %r8
               	jae	<addr>
               	leaq	0x1(%r8), %r15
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
               	addq	%r13, %rsi
               	cmpq	%rdi, %rdx
               	jae	<addr>
               	leaq	0x1(%rdx), %rax
               	movq	%rdx, <rip> # <addr>
               	movq	%rax, %rdx
               	jmp	<addr>
               	movl	$0x1, %ecx
               	movslq	%r15d, %r10
               	movq	%rdi, 0x30(%rsp)
               	cmpl	%r12d, %ecx
               	jae	<addr>
               	leaq	%cs:0x1(%rcx), %rdi
               	movq	%rcx, <rip> # <addr>
               	movq	%rsi, %rax
               	mulq	%r14
               	shrq	$0x2, %rdx
               	leal	(%rdx,%rdx,4), %eax
               	movl	%esi, %r11d
               	subl	%eax, %r11d
               	leaq	0x1(%rsi), %rbx
               	movq	%rbx, %rax
               	mulq	%r14
               	movq	%rdx, %rbp
               	shrq	$0x2, %rbp
               	movq	%r10, %rcx
               	testq	%rcx, %rcx
               	je	<addr>
               	cmpl	$0x1, %r11d
               	jne	<addr>
               	leaq	(%rbp,%rbp,4), %rax
               	movq	%rbx, %rdx
               	subq	%rax, %rdx
               	testq	%rdx, %rdx
               	je	<addr>
               	xorl	%ecx, %ecx
               	movq	%rdi, %rcx
               	cmpl	%r12d, %ecx
               	jb	<addr>
               	movq	0x30(%rsp), %rdi
               	xorl	%ecx, %ecx
               	movl	%edi, %edx
               	subl	0x38(%rsp), %edx
               	cmpl	%edx, %ecx
               	jae	<addr>
               	leaq	0x1(%rcx), %rax
               	movq	%rcx, <rip> # <addr>
               	cmpq	$0x1, %r15
               	je	<addr>
               	imulq	$0x1f, %rsi, %rsi
               	movq	%rax, %rcx
               	cmpl	%edx, %ecx
               	jb	<addr>
               	jmp	<addr>
               	leaq	(%rsi,%rcx), %rax
               	popq	%rbx
               	popq	%rbp
               	popq	%r12
               	popq	%r13
               	popq	%r14
               	popq	%r15
               	addq	$0x18, %rsp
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
