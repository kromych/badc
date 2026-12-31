
float_to_int_through_a_wider_type.x64:	file format elf64-x86-64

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

<int_of_long>:
               	cvttsd2si	%xmm0, %rax
               	movslq	%eax, %rax
               	retq

<int_of_long_f>:
               	cvttss2si	%xmm0, %rax
               	movslq	%eax, %rax
               	retq

<int_of_ulong>:
               	movapd	%xmm0, %xmm14
               	movabsq	$0x43e0000000000000, %r11 # imm = 0x43E0000000000000
               	movq	%r11, %xmm15
               	ucomisd	%xmm15, %xmm14
               	jae	<addr>
               	cvttsd2si	%xmm14, %rax
               	jmp	<addr>
               	subsd	%xmm15, %xmm14
               	cvttsd2si	%xmm14, %rax
               	movabsq	$-0x8000000000000000, %r11 # imm = 0x8000000000000000
               	orq	%r11, %rax
               	movslq	%eax, %rax
               	retq

<int_of_uint>:
               	cvttsd2si	%xmm0, %rax
               	movslq	%eax, %rax
               	retq

<short_of_long>:
               	cvttsd2si	%xmm0, %rax
               	movswq	%ax, %rax
               	retq

<short_of_uint>:
               	cvttsd2si	%xmm0, %rax
               	movswq	%ax, %rax
               	retq

<short_of_int>:
               	cvttsd2si	%xmm0, %rax
               	movswq	%ax, %rax
               	retq

<char_of_long>:
               	cvttsd2si	%xmm0, %rax
               	movsbq	%al, %rax
               	retq

<char_of_uint>:
               	cvttsd2si	%xmm0, %rax
               	movsbq	%al, %rax
               	retq

<uint_of_long>:
               	cvttsd2si	%xmm0, %rax
               	movl	%eax, %eax
               	retq

<through_objects>:
               	cvttsd2si	%xmm0, %rax
               	movslq	%eax, %rax
               	retq

<element>:
               	cvttsd2si	%xmm0, %rax
               	movslq	%eax, %rax
               	movl	(%rdi,%rax,4), %eax
               	retq

<next_element>:
               	cvttsd2si	%xmm0, %rax
               	incl	%eax
               	movslq	%eax, %rax
               	movl	(%rdi,%rax,4), %eax
               	retq

<is_positive>:
               	cvttsd2si	%xmm0, %rax
               	testl	%eax, %eax
               	setg	%al
               	movzbq	%al, %rax
               	retq

<both>:
               	testl	%edi, %edi
               	je	<addr>
               	cvttsd2si	%xmm0, %rax
               	movslq	%eax, %rax
               	retq
               	cvttsd2si	%xmm0, %rax
               	jmp	<addr>

<int_of_double>:
               	cvttsd2si	%xmm0, %rax
               	retq

<int_of_float>:
               	cvttss2si	%xmm0, %rax
               	retq

<element_of_double>:
               	cvttsd2si	%xmm0, %rax
               	movl	(%rdi,%rax,4), %eax
               	retq

<main>:
               	subq	$0x28, %rsp
               	movsd	<rip>, %xmm0 # <addr>
               	movsd	%xmm0, (%rsp)
               	movsd	<rip>, %xmm0 # <addr>
               	movsd	%xmm0, 0x8(%rsp)
               	movsd	<rip>, %xmm0 # <addr>
               	movsd	%xmm0, 0x10(%rsp)
               	movl	$0x4f32d05e, 0x18(%rsp) # imm = 0x4F32D05E
               	movsd	(%rsp), %xmm0
               	callq	<addr>
               	cmpq	$-0x4d2f0538, %rax      # imm = 0xB2D0FAC8
               	jne	<addr>
               	movss	0x18(%rsp), %xmm0
               	callq	<addr>
               	cmpq	$-0x4d2fa200, %rax      # imm = 0xB2D05E00
               	je	<addr>
               	movl	$0x1, %eax
               	addq	$0x28, %rsp
               	retq
               	movsd	(%rsp), %xmm0
               	callq	<addr>
               	cmpq	$-0x4d2f0538, %rax      # imm = 0xB2D0FAC8
               	jne	<addr>
               	movsd	(%rsp), %xmm0
               	callq	<addr>
               	cmpq	$-0x4d2f0538, %rax      # imm = 0xB2D0FAC8
               	je	<addr>
               	movl	$0x2, %eax
               	addq	$0x28, %rsp
               	retq
               	movsd	(%rsp), %xmm0
               	callq	<addr>
               	cmpq	$-0x538, %rax           # imm = 0xFAC8
               	jne	<addr>
               	movsd	(%rsp), %xmm0
               	callq	<addr>
               	cmpq	$-0x538, %rax           # imm = 0xFAC8
               	je	<addr>
               	movl	$0x3, %eax
               	addq	$0x28, %rsp
               	retq
               	movsd	<rip>, %xmm0 # <addr>
               	callq	<addr>
               	cmpq	$0x1170, %rax           # imm = 0x1170
               	jne	<addr>
               	movsd	<rip>, %xmm0 # <addr>
               	callq	<addr>
               	movl	$0xffffffff, %r11d      # imm = 0xFFFFFFFF
               	cmpq	%r11, %rax
               	je	<addr>
               	movl	$0x4, %eax
               	addq	$0x28, %rsp
               	retq
               	movsd	(%rsp), %xmm0
               	callq	<addr>
               	cmpq	$-0x38, %rax
               	jne	<addr>
               	movsd	(%rsp), %xmm0
               	callq	<addr>
               	cmpq	$-0x38, %rax
               	je	<addr>
               	movl	$0x5, %eax
               	addq	$0x28, %rsp
               	retq
               	movsd	(%rsp), %xmm0
               	callq	<addr>
               	cmpq	$-0x4d2f0538, %rax      # imm = 0xB2D0FAC8
               	jne	<addr>
               	movsd	(%rsp), %xmm0
               	callq	<addr>
               	testl	%eax, %eax
               	je	<addr>
               	movl	$0x6, %eax
               	addq	$0x28, %rsp
               	retq
               	movsd	0x8(%rsp), %xmm0
               	leaq	<rip>, %rdi # <addr>
               	callq	<addr>
               	cmpl	$0x14, %eax
               	jne	<addr>
               	movsd	0x8(%rsp), %xmm0
               	leaq	<rip>, %rdi # <addr>
               	callq	<addr>
               	cmpl	$0x1e, %eax
               	je	<addr>
               	movl	$0x7, %eax
               	addq	$0x28, %rsp
               	retq
               	movsd	(%rsp), %xmm0
               	movl	$0x1, %edi
               	callq	<addr>
               	cmpq	$-0x4d2f0538, %rax      # imm = 0xB2D0FAC8
               	jne	<addr>
               	movsd	0x10(%rsp), %xmm0
               	xorl	%edi, %edi
               	callq	<addr>
               	cmpq	$-0x7, %rax
               	je	<addr>
               	movl	$0x8, %eax
               	addq	$0x28, %rsp
               	retq
               	movsd	0x10(%rsp), %xmm0
               	callq	<addr>
               	cmpq	$-0x7, %rax
               	jne	<addr>
               	movss	<rip>, %xmm0 # <addr>
               	callq	<addr>
               	cmpq	$-0x2, %rax
               	je	<addr>
               	movl	$0x9, %eax
               	addq	$0x28, %rsp
               	retq
               	leaq	<rip>, %rax # <addr>
               	leaq	0x8(%rax), %rdi
               	movsd	<rip>, %xmm0 # <addr>
               	callq	<addr>
               	cmpl	$0x14, %eax
               	setne	%al
               	movzbq	%al, %rax
               	addq	$0x28, %rsp
               	retq
