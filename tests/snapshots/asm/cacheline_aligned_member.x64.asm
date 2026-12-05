
cacheline_aligned_member.x64:	file format elf64-x86-64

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
               	leaq	<rip>, %rax # <addr>
               	andq	$0x3f, %rax
               	testl	%eax, %eax
               	je	<addr>
               	movl	$0x11, %eax
               	retq
               	testl	%eax, %eax
               	je	<addr>
               	movl	$0x12, %eax
               	retq
               	leaq	<rip>, %rax # <addr>
               	testb	$0x3f, %al
               	je	<addr>
               	movl	$0x13, %eax
               	retq
               	leaq	<rip>, %rax # <addr>
               	addq	$0x40, %rax
               	testb	$0x3f, %al
               	je	<addr>
               	movl	$0x14, %eax
               	retq
               	leaq	<rip>, %rax # <addr>
               	movq	%rax, %rcx
               	andq	$0x3f, %rcx
               	testl	%ecx, %ecx
               	je	<addr>
               	movl	$0x15, %eax
               	retq
               	testl	%ecx, %ecx
               	je	<addr>
               	movl	$0x16, %eax
               	retq
               	leaq	0x40(%rax), %rcx
               	andq	$0x3f, %rcx
               	testl	%ecx, %ecx
               	jne	<addr>
               	testl	%ecx, %ecx
               	jne	<addr>
               	leaq	0x80(%rax), %rcx
               	andq	$0x3f, %rcx
               	testl	%ecx, %ecx
               	jne	<addr>
               	testl	%ecx, %ecx
               	jne	<addr>
               	addq	$0xc0, %rax
               	andq	$0x3f, %rax
               	testl	%eax, %eax
               	jne	<addr>
               	testl	%eax, %eax
               	jne	<addr>
               	movl	$0xb, <rip> # <addr>
               	movl	$0x21, <rip> # <addr>
               	movl	$0x2c, <rip> # <addr>
               	movl	$0x37, <rip> # <addr>
               	movl	<rip>, %eax # <addr>
               	cmpl	$0xb, %eax
               	jne	<addr>
               	movl	<rip>, %eax # <addr>
               	cmpl	$0x21, %eax
               	jne	<addr>
               	movl	<rip>, %eax # <addr>
               	cmpl	$0x2c, %eax
               	jne	<addr>
               	xorl	%eax, %eax
               	retq
               	movl	$0x17, %eax
               	retq
