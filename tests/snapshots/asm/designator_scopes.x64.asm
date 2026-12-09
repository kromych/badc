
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
               	movl	<rip>, %ecx # <addr>
               	addl	%eax, %ecx
               	movslq	<rip>, %rax # <addr>
               	addl	%eax, %ecx
               	cmpl	$0x17, %ecx
               	je	<addr>
               	movl	$0x1, %eax
               	testq	%rax, %rax
               	je	<addr>
               	retq
               	movl	<rip>, %eax # <addr>
               	movl	<rip>, %ecx # <addr>
               	addl	%ecx, %eax
               	movl	<rip>, %ecx # <addr>
               	addl	%ecx, %eax
               	movl	<rip>, %ecx # <addr>
               	addl	%ecx, %eax
               	cmpl	$0x12, %eax
               	je	<addr>
               	movl	$0x7, %eax
               	testq	%rax, %rax
               	je	<addr>
               	retq
               	movl	<rip>, %eax # <addr>
               	movl	<rip>, %ecx # <addr>
               	addl	%ecx, %eax
               	movl	<rip>, %ecx # <addr>
               	addl	%ecx, %eax
               	movl	<rip>, %ecx # <addr>
               	addl	%ecx, %eax
               	cmpl	$0x7, %eax
               	je	<addr>
               	movl	$0xf, %eax
               	retq
               	movl	<rip>, %eax # <addr>
               	movl	<rip>, %ecx # <addr>
               	addl	%eax, %ecx
               	movl	<rip>, %edx # <addr>
               	addl	%edx, %ecx
               	movl	<rip>, %edx # <addr>
               	addl	%edx, %ecx
               	cmpl	$0x7, %ecx
               	je	<addr>
               	movl	$0x11, %eax
               	jmp	<addr>
               	cmpl	$0x0, <rip> # <addr>
               	jne	<addr>
               	testl	%eax, %eax
               	jne	<addr>
               	movl	<rip>, %eax # <addr>
               	cmpl	$0x4, %eax
               	jne	<addr>
               	xorl	%eax, %eax
               	jmp	<addr>
               	movl	$0x14, %eax
               	jmp	<addr>
               	movl	$0x13, %eax
               	jmp	<addr>
               	movl	<rip>, %eax # <addr>
               	movl	<rip>, %ecx # <addr>
               	addl	%ecx, %eax
               	movl	<rip>, %ecx # <addr>
               	addl	%ecx, %eax
               	movl	<rip>, %ecx # <addr>
               	addl	%ecx, %eax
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
               	movl	<rip>, %ecx # <addr>
               	addl	%ecx, %eax
               	movl	<rip>, %ecx # <addr>
               	addl	%ecx, %eax
               	movl	<rip>, %ecx # <addr>
               	addl	%ecx, %eax
               	cmpl	$0xd, %eax
               	je	<addr>
               	movl	$0xc, %eax
               	jmp	<addr>
               	cmpl	$0x0, <rip> # <addr>
               	jne	<addr>
               	xorl	%eax, %eax
               	jmp	<addr>
               	movl	$0xe, %eax
               	jmp	<addr>
               	movl	<rip>, %ecx # <addr>
               	movl	<rip>, %edx # <addr>
               	addl	%edx, %ecx
               	movl	<rip>, %esi # <addr>
               	addl	%ecx, %esi
               	movl	<rip>, %ecx # <addr>
               	addl	%ecx, %esi
               	cmpl	$0x17, %esi
               	je	<addr>
               	movl	$0x3, %eax
               	jmp	<addr>
               	testq	%rax, %rax
               	jne	<addr>
               	testl	%ecx, %ecx
               	jne	<addr>
               	movl	<rip>, %eax # <addr>
               	cmpl	$0x9, %eax
               	jne	<addr>
               	cmpl	$0x9, %edx
               	je	<addr>
               	movl	$0x6, %eax
               	jmp	<addr>
               	xorl	%eax, %eax
               	jmp	<addr>
               	movl	$0x5, %eax
               	jmp	<addr>
