
designator_scopes.x64:	file format elf64-x86-64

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
               	movl	<rip>, %eax # <addr>
               	movl	<rip>, %ecx # <addr>
               	addl	%ecx, %eax
               	movl	%eax, %edx
               	addl	<rip>, %edx # <addr>
               	movslq	<rip>, %rax # <addr>
               	addl	%eax, %edx
               	cmpl	$0x17, %edx
               	je	<addr>
               	movl	$0x1, %eax
               	retq
               	movl	<rip>, %edx # <addr>
               	movl	<rip>, %esi # <addr>
               	addl	%esi, %edx
               	movl	%edx, %edi
               	addl	<rip>, %edi # <addr>
               	movl	<rip>, %edx # <addr>
               	addl	%edx, %edi
               	cmpl	$0x17, %edi
               	je	<addr>
               	movl	$0x3, %eax
               	jmp	<addr>
               	testq	%rax, %rax
               	jne	<addr>
               	testl	%edx, %edx
               	jne	<addr>
               	cmpl	$0x9, %ecx
               	jne	<addr>
               	cmpl	$0x9, %esi
               	je	<addr>
               	movl	$0x6, %eax
               	jmp	<addr>
               	movl	<rip>, %eax # <addr>
               	addl	<rip>, %eax # <addr>
               	addl	<rip>, %eax # <addr>
               	addl	<rip>, %eax # <addr>
               	cmpl	$0x12, %eax
               	je	<addr>
               	movl	$0x7, %eax
               	retq
               	movl	<rip>, %eax # <addr>
               	addl	<rip>, %eax # <addr>
               	addl	<rip>, %eax # <addr>
               	addl	<rip>, %eax # <addr>
               	cmpl	$0x12, %eax
               	je	<addr>
               	movl	$0x9, %eax
               	jmp	<addr>
               	cmpl	$0x0, <rip> # <addr>
               	jne	<addr>
               	cmpl	$0x0, <rip> # <addr>
               	je	<addr>
               	movl	$0xa, %eax
               	jmp	<addr>
               	movl	<rip>, %eax # <addr>
               	addl	<rip>, %eax # <addr>
               	addl	<rip>, %eax # <addr>
               	addl	<rip>, %eax # <addr>
               	cmpl	$0xd, %eax
               	je	<addr>
               	movl	$0xc, %eax
               	jmp	<addr>
               	cmpl	$0x0, <rip> # <addr>
               	jne	<addr>
               	movslq	<rip>, %rax # <addr>
               	movl	%eax, %edx
               	addl	<rip>, %edx # <addr>
               	movl	<rip>, %ecx # <addr>
               	addl	%ecx, %edx
               	addl	<rip>, %edx # <addr>
               	cmpl	$0x7, %edx
               	je	<addr>
               	movl	$0xf, %eax
               	retq
               	movl	<rip>, %edx # <addr>
               	movl	%edx, %esi
               	addl	<rip>, %esi # <addr>
               	addl	<rip>, %esi # <addr>
               	addl	<rip>, %esi # <addr>
               	cmpl	$0x7, %esi
               	je	<addr>
               	movl	$0x11, %eax
               	jmp	<addr>
               	testq	%rax, %rax
               	jne	<addr>
               	testl	%edx, %edx
               	jne	<addr>
               	cmpl	$0x4, %ecx
               	jne	<addr>
               	xorl	%eax, %eax
               	jmp	<addr>
               	movl	$0x14, %eax
               	jmp	<addr>
               	movl	$0x13, %eax
               	jmp	<addr>
               	movl	$0xe, %eax
               	jmp	<addr>
               	movl	$0x5, %eax
               	jmp	<addr>
