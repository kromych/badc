
read_before_store_promotes.x64:	file format elf64-x86-64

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

<fp_maybe>:
               	testl	%edi, %edi
               	je	<addr>
               	movabsq	$0x3ff8000000000000, %r11 # imm = 0x3FF8000000000000
               	movq	%r11, %xmm0
               	testl	%edi, %edi
               	je	<addr>
               	retq
               	movabsq	$0x4004000000000000, %r11 # imm = 0x4004000000000000
               	movq	%r11, %xmm0
               	jmp	<addr>

<f32_maybe>:
               	testl	%edi, %edi
               	je	<addr>
               	movl	$0x3e800000, %r11d      # imm = 0x3E800000
               	movq	%r11, %xmm0
               	testl	%edi, %edi
               	je	<addr>
               	retq
               	movl	$0x3f000000, %r11d      # imm = 0x3F000000
               	movq	%r11, %xmm0
               	jmp	<addr>

<probe>:
               	leaq	<rip>, %rdi # <addr>
               	movl	%edx, %ecx
               	movzwq	(%rdi,%rcx,2), %rcx
               	testl	%ecx, %ecx
               	je	<addr>
               	movl	$0x14, %eax
               	subq	%rcx, %rax
               	andq	$0xffff, %rax           # imm = 0xFFFF
               	cmpl	%esi, %eax
               	ja	<addr>
               	andq	$0xf, %rcx
               	cmpl	$0x9, %ecx
               	je	<addr>
               	movzwq	(%rdi,%rcx,2), %rcx
               	testl	%ecx, %ecx
               	jne	<addr>
               	xorl	%eax, %eax
               	retq
               	retq

<make>:
               	movl	$0x28, %eax
               	retq

<field_of_result>:
               	pushq	%rax
               	movl	$0x14, %edi
               	callq	<addr>
               	incq	%rax
               	popq	%r11
               	retq

<main>:
               	pushq	%rax
               	movl	$0x1, %edi
               	callq	<addr>
               	ucomisd	<rip>, %xmm0
               	jp	<addr>
               	jne	<addr>
               	xorl	%edi, %edi
               	callq	<addr>
               	ucomisd	<rip>, %xmm0
               	jp	<addr>
               	je	<addr>
               	movl	$0x3, %eax
               	popq	%r11
               	retq
               	movl	$0x1, %edi
               	callq	<addr>
               	ucomiss	<rip>, %xmm0
               	jp	<addr>
               	jne	<addr>
               	xorl	%edi, %edi
               	callq	<addr>
               	ucomiss	<rip>, %xmm0
               	jp	<addr>
               	je	<addr>
               	movl	$0x4, %eax
               	popq	%r11
               	retq
               	movl	$0x14, %edi
               	movl	$0x1e, %esi
               	movl	$0x1, %edx
               	callq	<addr>
               	cmpl	$0xb, %eax
               	jne	<addr>
               	movl	$0x14, %edi
               	movl	$0x5, %esi
               	movl	$0x1, %edx
               	callq	<addr>
               	testl	%eax, %eax
               	jne	<addr>
               	movl	$0x14, %edi
               	movl	$0x1e, %esi
               	movl	$0x3, %edx
               	callq	<addr>
               	testl	%eax, %eax
               	je	<addr>
               	movl	$0x8, %eax
               	popq	%r11
               	retq
               	movl	$0x14, %edi
               	callq	<addr>
               	cmpl	$0x29, %eax
               	je	<addr>
               	movl	$0xc, %eax
               	popq	%r11
               	retq
               	xorl	%eax, %eax
               	popq	%r11
               	retq
