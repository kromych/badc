
slot_coalesce_disjoint_temps.x64:	file format elf64-x86-64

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
               	xorl	%eax, %eax
               	movq	%rax, %rsi
               	movq	%rax, %rdi
               	jmp	<addr>
               	addl	%r8d, %edx
               	addl	%edx, %ecx
               	addl	%ecx, %esi
               	incq	%rax
               	cmpl	$0x40, %eax
               	jge	<addr>
               	movq	%rax, %r8
               	andq	$0x1, %r8
               	leaq	(%rax,%rax,2), %rdx
               	leaq	0x7(%rax), %rcx
               	testq	%r8, %r8
               	cmoveq	%rcx, %rdx
               	cmpl	$0xa, %edx
               	jle	<addr>
               	nopl	(%rax)
               	cmpl	$0x64, %edx
               	jge	<addr>
               	leal	-0x1(%rdx), %ecx
               	testb	$0x1, %cl
               	je	<addr>
               	cmpl	$0x32, %ecx
               	jle	<addr>
               	movl	%ecx, %r9d
               	shll	%r9d
               	addl	%r9d, %edx
               	addl	%edx, %ecx
               	addl	%ecx, %edi
               	leaq	(%rax,%rax,2), %rdx
               	leaq	0x7(%rax), %rcx
               	testq	%r8, %r8
               	cmoveq	%rcx, %rdx
               	cmpl	$0xa, %edx
               	jle	<addr>
               	nopl	(%rax,%rax)
               	cmpl	$0x64, %edx
               	jge	<addr>
               	leal	-0x1(%rdx), %ecx
               	testb	$0x1, %cl
               	je	<addr>
               	cmpl	$0x32, %ecx
               	jle	<addr>
               	movl	%ecx, %r8d
               	shll	%r8d
               	jmp	<addr>
               	movq	%rcx, %r8
               	jmp	<addr>
               	leal	0x1(%rdx), %ecx
               	jmp	<addr>
               	movq	%rcx, %r9
               	jmp	<addr>
               	leal	0x1(%rdx), %ecx
               	jmp	<addr>
               	xorl	%eax, %eax
               	movl	$0x1, %ecx
               	cmpl	%esi, %edi
               	cmovneq	%rcx, %rax
               	retq
