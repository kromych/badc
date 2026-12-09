
sroa_struct_fields_promote.x64:	file format elf64-x86-64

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
               	pushq	%rbx
               	movq	<rip>, %rdx # <addr>
               	leaq	(%rdx,%rdx,4), %rcx
               	leaq	0x1(%rdx), %rax
               	movq	%rdx, %rsi
               	shlq	%rsi
               	addq	%rcx, %rsi
               	leal	0x7(%rdx), %ecx
               	movswq	%cx, %rdi
               	movsbq	%dl, %r11
               	movq	%r11, %rcx
               	xorq	$0x7a, %rcx
               	leal	(%rax,%rax), %r8d
               	movq	%rax, %r9
               	shlq	%r9
               	addq	%r9, %rsi
               	addl	%eax, %edi
               	movswq	%di, %rdi
               	movsbq	%al, %rax
               	xorq	%rax, %rcx
               	movslq	%r8d, %rax
               	addq	%rsi, %rax
               	addq	%rdi, %rax
               	addq	%rax, %rcx
               	movq	%rdx, %rax
               	sarq	%rax
               	shll	$0x4, %eax
               	addl	%edx, %eax
               	movslq	%eax, %rax
               	addq	%rdx, %rax
               	shlq	%rax
               	addq	%rcx, %rax
               	imulq	$0x7, %rdx, %rcx
               	addq	$0x9, %rcx
               	leaq	(%rcx,%rcx,2), %rcx
               	leaq	(%rax,%rcx), %rbx
               	xorl	%edi, %edi
               	movl	$0x1, %ecx
               	movl	$0x5, %eax
               	movq	%rdi, %rsi
               	addq	%rax, %rsi
               	leaq	(%rax,%rdx), %r9
               	movl	$0x2, %r10d
               	cmpl	$0x2, %ecx
               	movq	%rdi, %rcx
               	cmovbq	%r10, %rcx
               	cmovbq	%r9, %rax
               	testl	%ecx, %ecx
               	jne	<addr>
               	leaq	(%rsi,%rsi,4), %rax
               	addq	%rax, %rbx
               	leaq	(%rdx,%rdx,4), %rcx
               	leaq	0x1(%rdx), %rax
               	movq	%rdx, %rsi
               	shlq	%rsi
               	addq	%rsi, %rcx
               	leal	0x7(%rdx), %esi
               	movswq	%si, %rsi
               	xorq	$0x7a, %r11
               	leal	(%rax,%rax), %edi
               	movq	%rax, %r8
               	shlq	%r8
               	addq	%r8, %rcx
               	addl	%eax, %esi
               	movswq	%si, %rsi
               	movsbq	%al, %rax
               	xorq	%rax, %r11
               	movslq	%edi, %rax
               	addq	%rcx, %rax
               	addq	%rsi, %rax
               	addq	%r11, %rax
               	cmpq	$0xb0, %rax
               	je	<addr>
               	movl	$0x1, %eax
               	popq	%rbx
               	retq
               	movq	%rdx, %rax
               	sarq	%rax
               	shll	$0x4, %eax
               	addl	%edx, %eax
               	movslq	%eax, %rax
               	addq	%rdx, %rax
               	cmpq	$0x16, %rax
               	je	<addr>
               	movl	$0x2, %eax
               	popq	%rbx
               	retq
               	imulq	$0x7, %rdx, %rax
               	addq	$0x9, %rax
               	cmpq	$0x1e, %rax
               	je	<addr>
               	movl	$0x3, %eax
               	popq	%rbx
               	retq
               	xorl	%edi, %edi
               	movl	$0x1, %ecx
               	movl	$0x5, %eax
               	movq	%rdi, %rsi
               	addq	%rax, %rsi
               	leaq	(%rax,%rdx), %r9
               	movl	$0x2, %r10d
               	cmpl	$0x2, %ecx
               	movq	%rdi, %rcx
               	cmovbq	%r10, %rcx
               	cmovbq	%r9, %rax
               	nopw	(%rax,%rax)
               	testl	%ecx, %ecx
               	jne	<addr>
               	cmpq	$0xd, %rsi
               	je	<addr>
               	movl	$0x4, %eax
               	popq	%rbx
               	retq
               	cmpq	$0x177, %rbx            # imm = 0x177
               	je	<addr>
               	movl	$0x5, %eax
               	popq	%rbx
               	retq
               	xorl	%eax, %eax
               	popq	%rbx
               	retq
