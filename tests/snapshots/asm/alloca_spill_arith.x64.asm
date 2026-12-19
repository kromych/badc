
alloca_spill_arith.x64:	file format elf64-x86-64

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
               	subq	$0x48, %rsp
               	pushq	%r15
               	pushq	%r14
               	pushq	%r13
               	pushq	%r12
               	pushq	%rbx
               	movl	$0x10000, %eax          # imm = 0x10000
               	movq	%rax, %r11
               	addq	$0xf, %r11
               	andq	$-0x10, %r11
               	movq	%rsp, %rdx
               	subq	%r11, %rdx
               	shrq	$0xc, %r11
               	testq	%r11, %r11
               	je	<addr>
               	subq	$0x1000, %rsp           # imm = 0x1000
               	movq	$0x0, (%rsp)
               	subq	$0x1, %r11
               	jne	<addr>
               	movq	%rdx, %rsp
               	movzbq	<rip>, %rcx # <addr>
               	movb	%cl, (%rdx)
               	movzbq	<rip>, %r13 # <addr>
               	movb	%r13b, 0x1(%rdx)
               	movzbq	<rip>, %r15 # <addr>
               	movb	%r15b, 0x2(%rdx)
               	movzbq	<rip>, %r14 # <addr>
               	movb	%r14b, 0x3(%rdx)
               	movzbq	<rip>, %rbx # <addr>
               	movb	%bl, 0x4(%rdx)
               	movzbq	<rip>, %r12 # <addr>
               	movb	%r12b, 0x5(%rdx)
               	movzbq	<rip>, %rax # <addr>
               	movb	%al, 0xffff(%rdx)
               	leaq	(%rcx,%r13), %r10
               	leaq	(%r15,%r14), %rsi
               	leaq	(%rbx,%r12), %rdi
               	leaq	(%r10,%r10,2), %r11
               	leaq	(%rsi,%rsi,4), %r8
               	imulq	$0x7, %rdi, %r9
               	cmpl	%esi, %r10d
               	movq	%r10, -0x30(%rbp)
               	movq	%r8, %r10
               	cmovlq	%r11, %r10
               	movq	%r10, -0x28(%rbp)
               	movq	-0x30(%rbp), %r10
               	cmpl	%edi, %esi
               	movq	%r10, -0x30(%rbp)
               	movq	%r9, %r10
               	cmovlq	%r8, %r10
               	movq	%r10, -0x20(%rbp)
               	movq	-0x30(%rbp), %r10
               	cmpl	%r10d, %edi
               	movq	%r10, -0x30(%rbp)
               	movq	%r11, %r10
               	cmovlq	%r9, %r10
               	movq	%r10, -0x18(%rbp)
               	movq	-0x30(%rbp), %r10
               	leal	(%rcx,%r13), %eax
               	addl	%r15d, %eax
               	addl	%r14d, %eax
               	addl	%ebx, %eax
               	addl	%r12d, %eax
               	addl	%r10d, %eax
               	addl	%esi, %eax
               	addl	%edi, %eax
               	addl	%r11d, %eax
               	addl	%r8d, %eax
               	addl	%r9d, %eax
               	addl	-0x28(%rbp), %eax
               	addl	-0x20(%rbp), %eax
               	movq	%r10, -0x30(%rbp)
               	movl	%eax, %r10d
               	addl	-0x18(%rbp), %r10d
               	movq	%r10, -0x18(%rbp)
               	cmpl	%r13d, %ecx
               	setl	%cl
               	movzbq	%cl, %rcx
               	cmpl	%r15d, %r13d
               	setl	%al
               	movzbq	%al, %rax
               	addl	%eax, %ecx
               	cmpl	%r14d, %r15d
               	setl	%al
               	movzbq	%al, %rax
               	addl	%eax, %ecx
               	cmpl	%ebx, %r14d
               	setl	%al
               	movzbq	%al, %rax
               	addl	%eax, %ecx
               	cmpl	%r12d, %ebx
               	setl	%al
               	movzbq	%al, %rax
               	addl	%eax, %ecx
               	movq	-0x30(%rbp), %r10
               	cmpl	%esi, %r10d
               	setg	%al
               	movzbq	%al, %rax
               	addl	%eax, %ecx
               	cmpl	%edi, %esi
               	setg	%al
               	movzbq	%al, %rax
               	addl	%eax, %ecx
               	cmpl	%r8d, %r11d
               	setne	%al
               	movzbq	%al, %rax
               	addl	%eax, %ecx
               	cmpl	%r9d, %r8d
               	setne	%al
               	movzbq	%al, %rax
               	addl	%eax, %ecx
               	cmpl	%r11d, %r9d
               	setne	%al
               	movzbq	%al, %rax
               	addl	%ecx, %eax
               	movq	-0x18(%rbp), %rsi
               	addl	%eax, %esi
               	movzbq	(%rdx), %rcx
               	movzbq	0xffff(%rdx), %rax
               	leal	(%rcx,%rax), %edi
               	movzbq	0x2(%rdx), %rcx
               	movzbq	0x3(%rdx), %rax
               	addl	%eax, %ecx
               	cmpl	$0xe0, %esi
               	jne	<addr>
               	cmpl	$0x8, %edi
               	jne	<addr>
               	cmpl	$0x7, %ecx
               	jne	<addr>
               	movl	$0x2a, %eax
               	leaq	-0x70(%rbp), %rsp
               	popq	%rbx
               	popq	%r12
               	popq	%r13
               	popq	%r14
               	popq	%r15
               	leave
               	retq
               	movl	$0x1, %eax
               	jmp	<addr>
