
returned_aggregate_read_past_its_lifetime_marker.x64:	file format elf64-x86-64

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

<k>:
               	movswq	%si, %rsi
               	movsbq	%dl, %rdx
               	movb	$0x0, <rip> # <addr>
               	movl	$0x3, %eax
               	retq

<main>:
               	movq	<rip>, %rdx # <addr>
               	xorl	%eax, %eax
               	movb	%al, <rip> # <addr>
               	movl	$0x3, %ecx
               	movq	%rcx, (%rdx)
               	movl	$0x1, %ecx
               	cmpq	$0x3, <rip> # <addr>
               	cmovneq	%rcx, %rax
               	retq
